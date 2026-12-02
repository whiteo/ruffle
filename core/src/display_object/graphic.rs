use crate::avm1::Object as Avm1Object;
use crate::avm2::{
    Activation as Avm2Activation, Avm2, ClassObject as Avm2ClassObject,
    StageObject as Avm2StageObject,
};
use crate::context::{RenderContext, UpdateContext};
use crate::display_object::scale9::{self, Aff, Grid, Placement};
use crate::display_object::{BoundsMode, DisplayObjectBase};
use crate::drawing::Drawing;
use crate::library::MovieLibrarySource;
use crate::prelude::*;
use crate::tag_utils::SwfMovie;
use crate::tessellation_cache::TessellationCache;
use crate::vminterface::Instantiator;
use core::fmt;
use gc_arena::barrier::unlock;
use gc_arena::lock::Lock;
use gc_arena::{Collect, Gc, Mutation};
use ruffle_common::utils::HasPrefixField;
use ruffle_render::backend::ShapeHandle;
use ruffle_render::bitmap::BitmapSource;
use ruffle_render::shape_utils::DistilledShape;
use ruffle_render::commands::CommandHandler;
use std::cell::{OnceCell, RefCell, RefMut};

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct Graphic<'gc>(Gc<'gc, GraphicData<'gc>>);

impl fmt::Debug for Graphic<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Graphic")
            .field("ptr", &Gc::as_ptr(self.0))
            .finish()
    }
}

#[derive(Clone, Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct GraphicData<'gc> {
    base: DisplayObjectBase<'gc>,
    shared: Lock<Gc<'gc, GraphicShared<'gc>>>,
    class: Lock<Option<Avm2ClassObject<'gc>>>,
    avm2_object: Lock<Option<Avm2StageObject<'gc>>>,
    /// This is lazily allocated on demand, to make `GraphicData` smaller in the common case.
    #[collect(require_static)]
    drawing: OnceCell<Box<RefCell<Drawing>>>,
    /// GFx Scale9Grid geometry for the current transforms.
    #[collect(require_static)]
    scale9: RefCell<Option<(Scale9Key, ShapeHandle)>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Scale9Key {
    chain: Aff,
    s9g: Aff,
    rect: Rectangle<Twips>,
    bounds: Rectangle<Twips>,
    world_scale: f64,
}

impl<'gc> Graphic<'gc> {
    /// Construct a `Graphic` from it's associated `Shape` tag.
    pub fn from_swf_tag(
        context: &mut UpdateContext<'gc>,
        swf_shape: swf::Shape,
        movie: SwfMovie<'gc>,
    ) -> Self {
        let shared = GraphicShared {
            id: swf_shape.id,
            shape_bounds: swf_shape.shape_bounds,
            edge_bounds: swf_shape.edge_bounds,
            shape: swf_shape,
            movie,
            scaled_handle: RefCell::new(TessellationCache::new()),
        };

        Graphic(Gc::new(
            context.gc(),
            GraphicData {
                base: Default::default(),
                shared: Lock::new(Gc::new(context.gc(), shared)),
                class: Lock::new(None),
                avm2_object: Lock::new(None),
                drawing: OnceCell::new(),
                scale9: RefCell::new(None),
            },
        ))
    }

    /// Construct an empty `Graphic`.
    pub fn empty(context: &mut UpdateContext<'gc>) -> Self {
        let shared = GraphicShared {
            id: 0,
            shape_bounds: Default::default(),
            edge_bounds: Default::default(),
            shape: swf::Shape {
                version: 32,
                id: 0,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                flags: swf::ShapeFlag::empty(),
                styles: swf::ShapeStyles {
                    fill_styles: Vec::new(),
                    line_styles: Vec::new(),
                },
                shape: Vec::new(),
            },
            movie: *context.root_swf,
            scaled_handle: RefCell::new(TessellationCache::new()),
        };

        Graphic(Gc::new(
            context.gc(),
            GraphicData {
                base: Default::default(),
                shared: Lock::new(Gc::new(context.gc(), shared)),
                class: Lock::new(None),
                avm2_object: Lock::new(None),
                drawing: OnceCell::new(),
                scale9: RefCell::new(None),
            },
        ))
    }

    pub fn instantiate(self, mc: &Mutation<'gc>) -> Self {
        Self(Gc::new(mc, (*self.0).clone()))
    }

    /// Whether the shape leaves any pixel (editor outlines skip invisible hit shapes).
    pub fn paints(self) -> bool {
        if let Some(drawing) = self.0.drawing.get() {
            return drawing.borrow().paints();
        }
        let shape = &self.0.shared.get().shape;
        let styles = |s: &swf::ShapeStyles| s.fill_styles.iter().any(crate::drawing::fill_paints) || s.line_styles.iter().any(|l| crate::drawing::fill_paints(l.fill_style()));
        styles(&shape.styles)
            || shape.shape.iter().any(|r| matches!(r, swf::ShapeRecord::StyleChange(c) if c.new_styles.as_ref().is_some_and(styles)))
    }

    /// The highest alpha any of the shape's fills has at a stage point (bitmap fills sampled, a bitmap
    /// missing from the library draws nothing); `None` when unknown: drawn shapes, visible lines.
    pub fn alpha_at(self, context: &UpdateContext<'gc>, global: Point<Twips>) -> Option<u8> {
        if self.0.drawing.get().is_some() {
            return None;
        }
        let shape = &self.0.shared.get().shape;
        let mut styles = vec![&shape.styles];
        styles.extend(shape.shape.iter().filter_map(|r| match r {
            swf::ShapeRecord::StyleChange(c) => c.new_styles.as_ref(),
            _ => None,
        }));
        if styles.iter().any(|s| s.line_styles.iter().any(|l| crate::drawing::fill_paints(l.fill_style()))) {
            return None;
        }
        let local = self.global_to_local(global)?;
        let library = context.library.library_for_movie(self.movie());
        let mut most = 0u8;
        for fill in styles.iter().flat_map(|s| s.fill_styles.iter()) {
            let a = match fill {
                swf::FillStyle::Bitmap { id, matrix, is_repeating, .. } => match library.and_then(|l| l.character_by_id(*id)) {
                    Some(crate::character::Character::Bitmap(b)) => bitmap_alpha(&b.compressed().decode().ok()?, matrix, *is_repeating, local)?,
                    None => 0,
                    Some(_) => return None,
                },
                _ => crate::drawing::fill_alpha_at(fill, local),
            };
            most = most.max(a);
        }
        Some(most)
    }

    pub fn drawing_mut(&self) -> RefMut<'_, Drawing> {
        self.0.drawing.get_or_init(Default::default).borrow_mut()
    }

    pub fn set_avm2_class(self, mc: &Mutation<'gc>, class: Avm2ClassObject<'gc>) {
        unlock!(Gc::write(mc, self.0), GraphicData, class).set(Some(class));
    }

    fn set_shared(self, mc: &Mutation<'gc>, shared: Gc<'gc, GraphicShared<'gc>>) {
        unlock!(Gc::write(mc, self.0), GraphicData, shared).set(shared);
    }

    /// Returns the best shape handle for the current scale, tessellating if necessary.
    ///
    /// Shapes are not tessellated when they are defined: the first draw tessellates
    /// at the scale it is drawn at.
    /// GFx renders shapes under a sprite with a Scale9Grid through the grid (see `scale9`).
    fn scale9_handle(self, context: &mut RenderContext<'_, 'gc>, world: &Matrix) -> Option<ShapeHandle> {
        let mut chain = Aff::from(self.base().matrix());
        let mut node = self.parent();
        let (sprite, rect) = loop {
            let p = node?;
            let r = p.scaling_grid();
            if r.x_min < r.x_max && r.y_min < r.y_max {
                break (p, r);
            }
            chain = Aff::from(p.base().matrix()).then(&chain);
            node = p.parent();
        };
        let s9g = Aff::from(sprite.base().matrix());
        let bounds = sprite.bounds(BoundsMode::Engine);
        let w = Aff::from(*world);
        let world_scale = (w.a * w.d - w.b * w.c).abs().sqrt();
        let key = Scale9Key { chain, s9g, rect, bounds, world_scale };
        if let Some((k, handle)) = &*self.0.scale9.borrow()
            && *k == key
        {
            return Some(handle.clone());
        }
        let back = s9g.then(&chain).inverse()?;
        let grid = Grid::new(rect, bounds, s9g);
        let place = Placement { grid: &grid, chain, back, world_scale };
        let shared = self.0.shared.get();
        let library = context.library.library_for_movie(shared.movie)?;
        let source = MovieLibrarySource { library };
        let distilled: DistilledShape<'_> = (&shared.shape).into();
        let size = |id| source.bitmap_size(id).map(|s| (s.width, s.height));
        let built = scale9::build(&distilled, &place, &size);
        let handle = context.renderer.register_shape_with_scale(built.distilled(), &source, world_scale as f32);
        *self.0.scale9.borrow_mut() = Some((key, handle.clone()));
        Some(handle)
    }

    fn get_or_retessellate_handle(
        self,
        context: &mut RenderContext<'_, 'gc>,
        current_scale: f32,
    ) -> ShapeHandle {
        // Since graphics are created from a shared shape, we may be able to reuse a
        // cached tessellation from another instance at a similar scale.
        let shared = self.0.shared.get();

        {
            let mut cache = shared.scaled_handle.borrow_mut();
            if let Some(handle) = cache.find_near_and_touch(current_scale) {
                // Found a cached handle at a similar scale; reuse it.
                return handle;
            }
        }

        // Tessellate at the current scale
        let library = context
            .library
            .library_for_movie(shared.movie)
            .expect("Graphic's movie has a library");
        let new_handle = context.renderer.register_shape_with_scale(
            (&shared.shape).into(),
            &MovieLibrarySource { library },
            current_scale,
        );

        {
            let mut cache = shared.scaled_handle.borrow_mut();
            tracing::debug!(
                "Graphic id={} retessellated: new_scale={:.2}, cache_size={}",
                shared.id,
                current_scale,
                cache.len()
            );
            cache.insert(current_scale, new_handle.clone());
        }

        new_handle
    }
}

impl<'gc> TDisplayObject<'gc> for Graphic<'gc> {
    fn base(self) -> Gc<'gc, DisplayObjectBase<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }

    fn id(self) -> CharacterId {
        self.0.shared.get().id
    }

    fn self_bounds(self, mode: BoundsMode) -> Rectangle<Twips> {
        let include_strokes = mode.includes_strokes();

        if let Some(drawing) = self.0.drawing.get() {
            drawing.borrow().self_bounds(include_strokes)
        } else if include_strokes {
            self.0.shared.get().shape_bounds
        } else {
            self.0.shared.get().edge_bounds
        }
    }

    fn construct_frame(self, context: &mut UpdateContext<'gc>) {
        if self.movie().is_action_script_3() && self.object2().is_none() {
            let class_object = self
                .0
                .class
                .get()
                .unwrap_or_else(|| context.avm2.classes().shape);

            let mut activation = Avm2Activation::from_nothing(context);

            match Avm2StageObject::for_display_object_childless(
                &mut activation,
                self.into(),
                class_object,
            ) {
                Ok(object) => self.set_object2(activation.context, object),
                Err(err) => {
                    Avm2::uncaught_error(
                        &mut activation,
                        Some(self.into()),
                        err,
                        "Error running AVM2 construction for shape",
                    );
                }
            }

            self.on_construction_complete(context);
        }
    }

    fn replace_with(self, context: &mut UpdateContext<'gc>, id: CharacterId) {
        // Static assets like Graphics can replace themselves via a PlaceObject tag with PlaceObjectAction::Replace.
        // This does not create a new instance, but instead swaps out the underlying static data to point to the new art.
        if let Some(new_graphic) = context
            .library
            .library_for_movie_mut(self.movie())
            .get_graphic(id)
        {
            self.set_shared(context.gc(), new_graphic.0.shared.get());
        } else {
            tracing::warn!("PlaceObject: expected Graphic at character ID {}", id);
        }
        self.invalidate_cached_bitmap();
    }

    fn render_self(self, context: &mut RenderContext<'_, 'gc>) {
        if !context.is_offscreen
            && !self
                .world_bounds(BoundsMode::Engine)
                .intersects(&context.stage.view_bounds())
        {
            // Off-screen; culled
            return;
        }

        if let Some(drawing) = self.0.drawing.get() {
            drawing.borrow().render(context);
        } else if !self.0.shared.get().shape.shape.is_empty() {
            let transform = context.transform_stack.transform();

            if crate::gfx_compat::enabled()
                && let Some(handle) = self.scale9_handle(context, &transform.matrix)
            {
                context.commands.render_shape(handle, transform);
                return;
            }

            // Calculate the current scale from the transform, to determine if
            // we can reuse a cached tessellation or need to retessellate.
            let matrix = &transform.matrix;
            let scale_x = f32::abs(matrix.a + matrix.c);
            let scale_y = f32::abs(matrix.b + matrix.d);
            let current_scale = ((scale_x * scale_x + scale_y * scale_y) / 2.0).sqrt();

            let handle = self.get_or_retessellate_handle(context, current_scale);

            context.commands.render_shape(handle, transform)
        }
    }

    fn hit_test_shape(
        self,
        _context: &mut UpdateContext<'gc>,
        point: Point<Twips>,
        options: HitTestOptions,
    ) -> bool {
        // Transform point to local coordinates and test.
        if (!options.contains(HitTestOptions::SKIP_INVISIBLE) || self.visible())
            && self.world_bounds(BoundsMode::Engine).contains(point)
        {
            let Some(local_matrix) = self.global_to_local_matrix() else {
                return false;
            };
            let point = local_matrix * point;
            if let Some(drawing) = self.0.drawing.get() {
                if drawing.borrow().hit_test(point, &local_matrix) {
                    return true;
                }
            } else {
                let shape = &self.0.shared.get().shape;
                return ruffle_render::shape_utils::shape_hit_test(shape, point, &local_matrix);
            }
        }

        false
    }

    fn post_instantiation(
        self,
        context: &mut UpdateContext<'gc>,
        _init_object: Option<Avm1Object<'gc>>,
        _instantiated_by: Instantiator,
        _run_frame: bool,
    ) {
        if self.movie().is_action_script_3() {
            self.set_default_instance_name(context);
        }
    }

    fn movie(self) -> SwfMovie<'gc> {
        self.0.shared.get().movie
    }

    fn object1(self) -> Option<Avm1Object<'gc>> {
        None
    }

    fn object2(self) -> Option<Avm2StageObject<'gc>> {
        self.0.avm2_object.get()
    }

    fn set_object2(self, context: &mut UpdateContext<'gc>, to: Avm2StageObject<'gc>) {
        let mc = context.gc();
        unlock!(Gc::write(mc, self.0), GraphicData, avm2_object).set(Some(to));
    }

    fn as_drawing(&self) -> Option<RefMut<'_, Drawing>> {
        Some(self.drawing_mut())
    }
}

/// Data shared between all instances of a Graphic.
#[derive(Collect)]
#[collect(no_drop)]
struct GraphicShared<'gc> {
    movie: SwfMovie<'gc>,
    id: CharacterId,

    #[collect(require_static)]
    shape: swf::Shape,

    #[collect(require_static)]
    shape_bounds: Rectangle<Twips>,

    #[collect(require_static)]
    edge_bounds: Rectangle<Twips>,

    #[collect(require_static)]
    scaled_handle: RefCell<TessellationCache>,
}

fn bitmap_alpha(bitmap: &ruffle_render::bitmap::Bitmap<'_>, matrix: &swf::Matrix, repeat: bool, local: Point<Twips>) -> Option<u8> {
    if bitmap.format() != ruffle_render::bitmap::BitmapFormat::Rgba {
        return Some(255);
    }
    let (w, h) = (i64::from(bitmap.width()), i64::from(bitmap.height()));
    if w == 0 || h == 0 {
        return Some(0);
    }
    let p = ruffle_render::matrix::Matrix::from(*matrix).inverse()? * local;
    let (x, y) = (i64::from(p.x.get()), i64::from(p.y.get()));
    let (x, y) = if repeat { (x.rem_euclid(w), y.rem_euclid(h)) } else { (x.clamp(0, w - 1), y.clamp(0, h - 1)) };
    bitmap.data().get(((y * w + x) * 4 + 3) as usize).copied()
}
