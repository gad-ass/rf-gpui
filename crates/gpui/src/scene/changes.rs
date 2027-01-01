//! Which part of the window a scene changes against the one before it, so that a renderer can leave the rest as it is.

use super::{
    MonochromeSprite, PaintedPath, PolychromeSprite, Quad, Scene, Shadow, SubpixelSprite, Underline,
};
use crate::{Bounds, ContentMask, ScaledPixels, TransformationMatrix};

/// What [`SceneChanges::note`] found.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SceneChange {
    /// Nothing is known of the scene before: everything has to be drawn.
    Everything,
    /// The two scenes draw the same picture.
    Nothing,
    /// The pictures differ inside these bounds only.
    Within(Bounds<ScaledPixels>),
}

/// Remembers the scene drawn last and compares the next one with it.
///
/// The primitives of each kind are sorted in drawing order, so those that are the same at the start
/// and at the end of both lists are passed over, and the bounds of all that is between them, in
/// either scene, are the change. A primitive that only moved in the order counts as changed: too
/// much may be reported, never too little.
#[derive(Default)]
pub struct SceneChanges {
    known: bool,
    shadows: Vec<Shadow>,
    quads: Vec<Quad>,
    paths: Vec<PaintedPath>,
    underlines: Vec<Underline>,
    monochrome_sprites: Vec<MonochromeSprite>,
    subpixel_sprites: Vec<SubpixelSprite>,
    polychrome_sprites: Vec<PolychromeSprite>,
}

impl SceneChanges {
    /// Forgets the last scene: the next one changes everything.
    pub fn forget(&mut self) {
        self.known = false;
    }

    /// Compares `scene` (finished) with the one noted before and remembers it in its place.
    ///
    /// The contents of the atlas are not looked at: the caller forgets the last scene when a tile may
    /// have been given to another image.
    pub fn note(&mut self, scene: &Scene) -> SceneChange {
        let mut area = None;
        note_kind(&mut self.shadows, &scene.shadows, &mut area, |it| {
            clipped(it.bounds, it.content_mask)
        });
        note_kind(&mut self.quads, &scene.quads, &mut area, |it| {
            clipped(it.bounds, it.content_mask)
        });
        note_kind(&mut self.paths, &scene.paths, &mut area, |it| {
            clipped(it.bounds, it.paint.content_mask)
        });
        note_kind(&mut self.underlines, &scene.underlines, &mut area, |it| {
            clipped(it.bounds, it.content_mask)
        });
        note_kind(
            &mut self.monochrome_sprites,
            &scene.monochrome_sprites,
            &mut area,
            |it| transformed(it.bounds, it.content_mask, it.transformation),
        );
        note_kind(
            &mut self.subpixel_sprites,
            &scene.subpixel_sprites,
            &mut area,
            |it| transformed(it.bounds, it.content_mask, it.transformation),
        );
        note_kind(
            &mut self.polychrome_sprites,
            &scene.polychrome_sprites,
            &mut area,
            |it| clipped(it.bounds, it.content_mask),
        );
        if !std::mem::replace(&mut self.known, true) {
            return SceneChange::Everything;
        }
        area.map_or(SceneChange::Nothing, SceneChange::Within)
    }
}

fn clipped(bounds: Bounds<ScaledPixels>, mask: ContentMask<ScaledPixels>) -> Bounds<ScaledPixels> {
    bounds.intersect(&mask.bounds)
}

/// A turned or scaled sprite is somewhere inside its content mask; where exactly is not worked out.
fn transformed(
    bounds: Bounds<ScaledPixels>,
    mask: ContentMask<ScaledPixels>,
    transformation: TransformationMatrix,
) -> Bounds<ScaledPixels> {
    if transformation == TransformationMatrix::unit() {
        clipped(bounds, mask)
    } else {
        mask.bounds
    }
}

fn note_kind<T: Clone + PartialEq>(
    old: &mut Vec<T>,
    new: &[T],
    area: &mut Option<Bounds<ScaledPixels>>,
    bounds_of: impl Fn(&T) -> Bounds<ScaledPixels>,
) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    if start == old.len() && start == new.len() {
        return;
    }
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let changed = old[start..old.len() - end]
        .iter()
        .chain(&new[start..new.len() - end]);
    for bounds in changed.map(bounds_of) {
        if bounds.size.width.0 > 0. && bounds.size.height.0 > 0. {
            *area = Some(area.map_or(bounds, |area| area.union(&bounds)));
        }
    }
    old.truncate(start);
    old.extend_from_slice(&new[start..]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Hsla, point, size};

    fn square(x: f32, y: f32, side: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(ScaledPixels(x), ScaledPixels(y)),
            size: size(ScaledPixels(side), ScaledPixels(side)),
        }
    }

    fn quad(x: f32, y: f32, side: f32, hue: f32) -> Quad {
        Quad {
            bounds: square(x, y, side),
            content_mask: ContentMask {
                bounds: square(0., 0., 100.),
            },
            border_color: Hsla {
                h: hue,
                s: 1.,
                l: 0.5,
                a: 1.,
            },
            ..Default::default()
        }
    }

    fn scene(quads: &[Quad]) -> Scene {
        let mut scene = Scene::default();
        for quad in quads {
            scene.insert_primitive(quad.clone());
        }
        scene.finish();
        scene
    }

    #[test]
    fn only_what_differs_is_reported() {
        let mut changes = SceneChanges::default();
        let (back, a) = (quad(0., 0., 100., 0.), quad(10., 10., 10., 0.1));
        assert_eq!(
            changes.note(&scene(&[back.clone(), a.clone()])),
            SceneChange::Everything
        );
        assert_eq!(
            changes.note(&scene(&[back.clone(), a.clone()])),
            SceneChange::Nothing
        );
        // one more on top, then that one moved (both places), then gone
        let (b, moved) = (quad(40., 40., 10., 0.2), quad(60., 40., 10., 0.2));
        assert_eq!(
            changes.note(&scene(&[back.clone(), a.clone(), b])),
            SceneChange::Within(square(40., 40., 10.))
        );
        assert_eq!(
            changes.note(&scene(&[back.clone(), a.clone(), moved])),
            SceneChange::Within(Bounds {
                origin: point(ScaledPixels(40.), ScaledPixels(40.)),
                size: size(ScaledPixels(30.), ScaledPixels(10.)),
            })
        );
        assert_eq!(
            changes.note(&scene(&[back.clone(), a.clone()])),
            SceneChange::Within(square(60., 40., 10.))
        );
        // the one behind changes: all it covers does
        assert_eq!(
            changes.note(&scene(&[quad(0., 0., 100., 0.9), a.clone()])),
            SceneChange::Within(square(0., 0., 100.))
        );
        changes.forget();
        assert_eq!(
            changes.note(&scene(&[back, a])),
            SceneChange::Everything,
            "after forgetting"
        );
    }

    #[test]
    fn what_is_outside_its_mask_changes_nothing() {
        let mut changes = SceneChanges::default();
        changes.note(&scene(&[quad(0., 0., 100., 0.)]));
        assert_eq!(
            changes.note(&scene(&[quad(0., 0., 100., 0.), quad(95., 95., 20., 0.3)])),
            SceneChange::Within(square(95., 95., 5.))
        );
    }
}
