//! The comp as the numbers that go into a film.

use crate::passes::{Onto, shader};
use crate::read::Back;
use crate::renderer::{view, view_number};
use crate::{RenderError, Renderer, Shot, Sources};
use app_color::Curve;
use app_geom::Mat3;
use app_media::{FilmColor, RgbaImage};
use app_project::Project;

impl Renderer {
    /// The whole comp, or what comes into an Output node, in the colours of the film: in Rec.709 exactly what the viewer shows. `alpha` =
    /// what is see-through stays so, and the colours are not multiplied with it. Without it the comp lies on black, mixed
    /// in light as all else in it. The viewer has its checkerboard there, so only what covers can look the same.
    ///
    /// Give it `Files::to_export`: a file that can not be read is then an error, not a hole.
    pub fn deliver(
        &mut self,
        project: &Project,
        shot: &Shot,
        sources: &Sources,
        how: (FilmColor, bool),
    ) -> Result<RgbaImage, RenderError> {
        let picture = self.deliver_later(project, shot, sources, how)?;
        self.delivered(picture)
    }

    /// The same, but it only begins: the card draws it while something else is done, such as beginning the next one.
    pub fn deliver_later(
        &mut self,
        project: &Project,
        shot: &Shot,
        sources: &Sources,
        (color, alpha): (FilmColor, bool),
    ) -> Result<Delivery, RenderError> {
        let comp = project.comp(shot.comp).ok_or(RenderError::NoComp)?;
        let profile = app_color::profiles().find(|p| FilmColor::from_profile(p.code) == Some(color));
        let profile = profile.unwrap_or(app_color::PLAIN);
        let curve = match profile.curve {
            Curve::Pq => 1.0,
            Curve::Hlg => 2.0,
            _ => 0.0,
        };
        let light = self.light_for((project, shot, sources), curve > 0.0 || comp.color_view.is_hdr())?;
        let size = light.texture.size();
        let wanted = shot.output.as_ref().and_then(|o| project.film_facts(o)).map_or(comp.size, |f| f.size);
        let wanted = wanted.map(|n| n.div_ceil(shot.divide.max(1)));
        if size != wanted {
            return Err(RenderError::Card(format!("it can not hold {} x {} pixels", wanted[0], wanted[1])));
        }
        let to_film = Mat3(profile.to_rec709).inverse().unwrap_or(Mat3::IDENTITY);
        let [a, b, c] = to_film.0.map(|[r, g, b]| [r, g, b, 0.0]);
        let how = [view_number(view(project, shot)), curve, f64::from(u8::from(!alpha)), 0.0];
        let numbers = self.passes.watched(|passes| {
            let target = passes.room_for(size, wgpu::TextureFormat::Rgba16Uint);
            passes.draw(shader!("deliver"), &[how, a, b, c], &[&light.texture], Onto::Nothing, &target);
            passes.made(&target);
            Ok(target)
        })?;
        self.send_back(&numbers).map(Delivery)
    }

    /// Waits until a picture that was begun is finished.
    pub fn delivered(&mut self, Delivery(back): Delivery) -> Result<RgbaImage, RenderError> {
        let size @ [width, height] = back.size;
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        self.take(back, |row| {
            let row = row.as_chunks::<8>().0.iter();
            pixels.extend(
                row.map(|[r, s, g, h, b, c, a, t]| [[*r, *s], [*g, *h], [*b, *c], [*a, *t]].map(u16::from_le_bytes)),
            );
        })?;
        Ok(RgbaImage { size, pixels })
    }
}

/// A picture for a film that the card still works on. See `Renderer::deliver_later`.
pub struct Delivery(Back);
