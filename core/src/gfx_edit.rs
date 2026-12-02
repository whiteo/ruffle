//! Editor access to a running movie's display list (L2ReXDat): pick by point, inspect, move, remove and
//! copy objects addressed by path from the stage (GFx hosts load each window movie onto it). A path
//! segment is the instance name when it is explicit and unique among its siblings, else `@<class>` when
//! the class is, else `#<render index>`.

use crate::avm2::activation::Activation as Avm2Activation;
use crate::avm2::{FunctionArgs, TObject as _, Value as Avm2Value};
use crate::context::UpdateContext;
use crate::display_object::BoundsMode;
use crate::external::Value;
use crate::prelude::*;
use crate::string::AvmString;

pub struct Node {
    pub segment: String,
    pub class: String,
    pub children: usize,
    pub visible: bool,
}

pub struct Info {
    pub class: String,
    /// Viewport pixels: x0, y0, x1, y1.
    pub bounds: [f64; 4],
    pub props: Vec<(String, Value)>,
}

const PROPS: &[&str] = &["x", "y", "width", "height", "scaleX", "scaleY", "rotation", "alpha", "visible", "enabled", "label", "text"];

fn class_of<'gc>(obj: DisplayObject<'gc>, context: &UpdateContext<'gc>) -> String {
    obj.object2().map(|o| crate::avm2::Object::from(o).instance_of_class_name(context.gc()).to_string()).unwrap_or_default()
}

fn segment<'gc>(context: &UpdateContext<'gc>, obj: DisplayObject<'gc>) -> String {
    let Some(parent) = obj.parent().and_then(|p| p.as_container()) else { return String::new() };
    let name = obj.name().filter(|_| obj.has_explicit_name());
    if let Some(name) = name {
        let same = parent.iter_render_list().filter(|c| c.has_explicit_name() && c.name() == Some(name)).count();
        if same == 1 {
            return name.to_string();
        }
    }
    let class = class_of(obj, context);
    if !class.is_empty() && parent.iter_render_list().filter(|c| class_of(*c, context) == class).count() == 1 {
        return format!("@{class}");
    }
    let index = parent.iter_render_list().position(|c| DisplayObject::ptr_eq(c, obj)).unwrap_or(0);
    format!("#{index}")
}

fn path_of<'gc>(context: &UpdateContext<'gc>, obj: DisplayObject<'gc>) -> Vec<String> {
    let stage: DisplayObject<'gc> = context.stage.into();
    let mut out = Vec::new();
    let mut cur = obj;
    while !DisplayObject::ptr_eq(stage, cur) {
        let Some(parent) = cur.parent() else { break };
        out.push(segment(context, cur));
        cur = parent;
    }
    out.reverse();
    out
}

fn resolve<'gc>(context: &UpdateContext<'gc>, path: &[String]) -> Option<DisplayObject<'gc>> {
    let mut cur: DisplayObject<'gc> = context.stage.into();
    for seg in path {
        let c = cur.as_container()?;
        cur = if let Some(i) = seg.strip_prefix('#') {
            c.child_by_index(i.parse().ok()?)?
        } else if let Some(class) = seg.strip_prefix('@') {
            c.iter_render_list().find(|k| class_of(*k, context) == class)?
        } else {
            c.iter_render_list().find(|k| k.has_explicit_name() && k.name().is_some_and(|n| n.to_string() == *seg))?
        };
    }
    Some(cur)
}

fn to_view(context: &UpdateContext<'_>, r: Rectangle<Twips>) -> [f64; 4] {
    let m = context.stage.view_matrix();
    let a = m * Point::new(r.x_min, r.y_min);
    let b = m * Point::new(r.x_max, r.y_max);
    [a.x.to_pixels(), a.y.to_pixels(), b.x.to_pixels(), b.y.to_pixels()]
}

fn component<'gc>(context: &UpdateContext<'gc>, obj: DisplayObject<'gc>) -> bool {
    let class = class_of(obj, context);
    !class.is_empty() && !class.starts_with("flash.")
}

/// Whether the object's own content leaves a pixel: not a fully transparent shape (a hit area) nor an
/// empty text field without border or background.
fn paints_self(obj: DisplayObject<'_>) -> bool {
    if let DisplayObject::Graphic(g) = obj {
        return g.paints();
    }
    if let Some(t) = obj.as_edit_text() {
        return t.has_border() || t.has_background() || t.text().iter().any(|c| !matches!(c, 0x20 | 0x09 | 0x0a | 0x0d | 0xa0));
    }
    if let Some(m) = obj.as_movie_clip() {
        return m.drawing().is_some_and(|d| d.paints());
    }
    obj.as_container().is_none()
}

fn seen(obj: DisplayObject<'_>) -> bool {
    obj.visible() && obj.alpha() > 0.0 && obj.clip_depth() == 0
}

/// Every chain of objects from the stage down to a hit leaf, topmost leaf first.
fn hits<'gc>(context: &mut UpdateContext<'gc>, obj: DisplayObject<'gc>, point: Point<Twips>, chain: &mut Vec<DisplayObject<'gc>>, out: &mut Vec<Vec<DisplayObject<'gc>>>) {
    let Some(c) = obj.as_container() else { return };
    let options = HitTestOptions::SKIP_INVISIBLE | HitTestOptions::SKIP_MASK;
    let kids: Vec<DisplayObject<'gc>> = c.iter_render_list().collect();
    for k in kids.into_iter().rev() {
        if !seen(k) || k.maskee().is_some() || !k.hit_test_shape(context, point, options) {
            continue;
        }
        chain.push(k);
        let before = out.len();
        hits(context, k, point, chain, out);
        let clear = matches!(k, DisplayObject::Graphic(g) if g.alpha_at(context, point).is_some_and(|a| a < crate::drawing::SEEN_ALPHA));
        if out.len() == before && paints_self(k) && !clear {
            out.push(chain.clone());
        }
        chain.pop();
    }
}

/// The object under a viewport pixel: the component (a non-`flash.*` class such as a button or a text
/// input) holding the topmost drawn leaf. When that leaf is a plain overlay of the component (a caption
/// lying over a text input), the component under it inside the same holder takes the pick. With `leaf`
/// the topmost drawn leaf itself.
pub fn pick(context: &mut UpdateContext<'_>, x: f64, y: f64, leaf: bool) -> Option<Vec<String>> {
    let point = context.stage.inverse_view_matrix() * Point::from_pixels(x, y);
    let mut out = Vec::new();
    hits(context, context.stage.into(), point, &mut Vec::new(), &mut out);
    let first = out.first()?;
    let top = *first.last()?;
    if leaf {
        return Some(path_of(context, top));
    }
    let Some(ci) = first.iter().rposition(|o| component(context, *o)) else { return Some(path_of(context, top)) };
    let holder = first[ci];
    let under = out[1..].iter().find_map(|chain| {
        if chain.len() <= ci || !DisplayObject::ptr_eq(chain[ci], holder) {
            return None;
        }
        chain.iter().rposition(|o| component(context, *o)).filter(|j| *j > ci).map(|j| chain[j])
    });
    let overlay = first.len() > ci + 1 && !first[ci + 1..].iter().any(|o| component(context, *o));
    let chosen = if overlay && first.len() == ci + 2 { under.unwrap_or(holder) } else { holder };
    Some(path_of(context, chosen))
}

/// What the object shows: hidden or transparent children, masks, transparent shapes (hit areas) and empty
/// text fields are left out; Flash `getBounds` counts them all.
fn shown_bounds(obj: DisplayObject<'_>, matrix: &Matrix) -> Rectangle<Twips> {
    if let Some(r) = obj.scroll_rect() {
        return *matrix * Rectangle { x_min: Twips::ZERO, y_min: Twips::ZERO, x_max: r.width(), y_max: r.height() };
    }
    let mut bounds = if paints_self(obj) { *matrix * obj.self_bounds(BoundsMode::Engine) } else { Rectangle::INVALID };
    if let Some(c) = obj.as_container() {
        for k in c.iter_render_list().filter(|k| seen(*k)) {
            bounds = bounds.union(&shown_bounds(k, &(*matrix * k.base().matrix())));
        }
    }
    bounds
}

pub fn children(context: &mut UpdateContext<'_>, path: &[String]) -> Vec<Node> {
    let Some(c) = resolve(context, path).and_then(|o| o.as_container()) else { return Vec::new() };
    let kids: Vec<DisplayObject<'_>> = c.iter_render_list().collect();
    kids.into_iter()
        .map(|k| Node {
            segment: segment(context, k),
            class: class_of(k, context),
            children: k.as_container().map_or(0, |c| c.num_children()),
            visible: k.visible(),
        })
        .collect()
}

fn avm2<'gc, R>(context: &mut UpdateContext<'gc>, f: impl FnOnce(&mut Avm2Activation<'_, 'gc>) -> Option<R>) -> Option<R> {
    let domain = context.library.library_for_movie(*context.root_swf)?.avm2_domain();
    let mut activation = Avm2Activation::from_domain(context, domain);
    f(&mut activation)
}

pub fn bounds(context: &mut UpdateContext<'_>, path: &[String]) -> Option<[f64; 4]> {
    let obj = resolve(context, path)?;
    Some(to_view(context, shown_bounds(obj, &obj.local_to_global_matrix_without_own_scroll_rect())))
}

pub fn info(context: &mut UpdateContext<'_>, path: &[String]) -> Option<Info> {
    let obj = resolve(context, path)?;
    let class = class_of(obj, context);
    let bounds = to_view(context, shown_bounds(obj, &obj.local_to_global_matrix_without_own_scroll_rect()));
    let target = Avm2Value::from(obj.object2()?);
    let props = avm2(context, |activation| {
        let mut out = Vec::new();
        for p in PROPS {
            let key = AvmString::new_utf8(activation.gc(), *p);
            let Ok(v) = target.get_public_property(key, activation) else { continue };
            if matches!(v, Avm2Value::Undefined) {
                continue;
            }
            if let Ok(v) = Value::from_avm2(activation, v) {
                out.push(((*p).to_owned(), v));
            }
        }
        Some(out)
    })
    .unwrap_or_default();
    Some(Info { class, bounds, props })
}

pub fn set(context: &mut UpdateContext<'_>, path: &[String], prop: &str, value: Value) -> bool {
    let Some(obj) = resolve(context, path).and_then(|o| o.object2()) else { return false };
    let target = Avm2Value::from(obj);
    avm2(context, |activation| {
        let v = value.into_avm2(activation.context);
        let key = AvmString::new_utf8(activation.gc(), prop);
        target.set_public_property(key, v, activation).ok()
    })
    .is_some()
}

/// Parent-local pixels that the viewport move `from` -> `to` makes for the object at `path`.
pub fn local_delta(context: &mut UpdateContext<'_>, path: &[String], from: (f64, f64), to: (f64, f64)) -> Option<(f64, f64)> {
    let parent = resolve(context, path)?.parent()?;
    let inv = context.stage.inverse_view_matrix();
    let a = parent.global_to_local(inv * Point::from_pixels(from.0, from.1))?;
    let b = parent.global_to_local(inv * Point::from_pixels(to.0, to.1))?;
    Some(((b.x - a.x).to_pixels(), (b.y - a.y).to_pixels()))
}

/// Plain siblings (no component class: captions, overlays) lying inside the object's box: the movie
/// draws a text input's caption as a separate text field over it, so they move with it.
pub fn attached(context: &mut UpdateContext<'_>, path: &[String]) -> Vec<Vec<String>> {
    let Some(obj) = resolve(context, path) else { return Vec::new() };
    let Some(parent) = obj.parent().and_then(|p| p.as_container()) else { return Vec::new() };
    let boxed = |o: DisplayObject<'_>| o.bounds_with_transform(&o.base().matrix(), BoundsMode::Script);
    let outer = boxed(obj);
    let slack = Twips::from_pixels(2.0);
    let kids: Vec<DisplayObject<'_>> = parent.iter_render_list().filter(|k| !DisplayObject::ptr_eq(*k, obj) && !component(context, *k)).collect();
    kids.into_iter()
        .filter(|k| {
            let b = boxed(*k);
            b.is_valid() && b.x_min >= outer.x_min - slack && b.y_min >= outer.y_min - slack && b.x_max <= outer.x_max + slack && b.y_max <= outer.y_max + slack
        })
        .map(|k| path_of(context, k))
        .collect()
}

pub fn remove(context: &mut UpdateContext<'_>, path: &[String]) -> bool {
    let Some(obj) = resolve(context, path) else { return false };
    let (Some(child), Some(parent)) = (obj.object2(), obj.parent().and_then(|p| p.object2())) else { return false };
    let (child, parent) = (Avm2Value::from(child), Avm2Value::from(parent));
    avm2(context, |activation| {
        let name = AvmString::new_utf8(activation.gc(), "removeChild");
        parent.call_public_property(name, FunctionArgs::from_slice(&[child]), activation).ok()
    })
    .is_some()
}

/// A new instance of the object's class beside it (one render index above, `offset` pixels away),
/// named `<name>_<n>`, with its label and text copied; returns its path.
pub fn duplicate(context: &mut UpdateContext<'_>, path: &[String], offset: f64) -> Option<Vec<String>> {
    let obj = resolve(context, path)?;
    let parent = obj.parent()?;
    let index = parent.as_container()?.iter_render_list().position(|c| DisplayObject::ptr_eq(c, obj))?;
    let taken: Vec<String> = parent.as_container()?.iter_render_list().filter_map(|c| c.name()).map(|n| n.to_string()).collect();
    let base = obj.name().filter(|_| obj.has_explicit_name()).map_or_else(|| "copy".to_owned(), |n| n.to_string());
    let name = (1..).map(|n| format!("{base}_{n}")).find(|c| !taken.contains(c))?;
    let (source, holder) = (Avm2Value::from(obj.object2()?), Avm2Value::from(parent.object2()?));
    let made = avm2(context, |activation| {
        let ctor = source.get_public_property(AvmString::new_utf8(activation.gc(), "constructor"), activation).ok()?;
        let copy = ctor.construct(activation, FunctionArgs::from_slice(&[])).ok()?;
        let at = Avm2Value::from(index as f64 + 1.0);
        holder
            .call_public_property(AvmString::new_utf8(activation.gc(), "addChildAt"), FunctionArgs::from_slice(&[copy, at]), activation)
            .ok()?;
        for p in ["x", "y", "label", "text", "scaleX", "scaleY", "rotation", "alpha"] {
            let key = AvmString::new_utf8(activation.gc(), p);
            let Ok(mut v) = source.get_public_property(key, activation) else { continue };
            if matches!(v, Avm2Value::Undefined) {
                continue;
            }
            if p == "x" || p == "y" {
                v = Avm2Value::from(v.coerce_to_number(activation).ok()? + offset);
            }
            let _ = copy.set_public_property(key, v, activation);
        }
        copy.as_object()?.as_display_object()
    })?;
    made.set_name(context.gc(), AvmString::new_utf8(context.gc(), &name));
    made.set_has_explicit_name(true);
    Some(path_of(context, made))
}
