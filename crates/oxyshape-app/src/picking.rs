//! Attribute a single pointer ray to the editable row that supplies the
//! visible boundary. Never read back the viewport or change the render recipe.
mod distance;

use crate::editor::Selection;
use glam::Vec3;
use oxyshape_core::{
    Aabb, Project, Row,
    sdf::{BlendProfile, OperandSymmetry, Operation, PreparedStack},
};

pub struct Scene {
    stack: PreparedStack,
    bounds: Aabb,
}

// A scratch style travels with its primitive through disabled-row filtering,
// group seed trimming and both levels of array expansion. The 64-slot limit
// leaves ample room for the row and member indices. Keep paint flags intact.
fn tagged_stack(project: &Project) -> PreparedStack {
    let mut recipe = project.recipe();
    let mut styles = recipe.styles.shapes.iter_mut();
    for (row, item) in project.rows.iter().enumerate() {
        let count = match item {
            Row::Shape { .. } => 1,
            Row::Group { members, .. } => members.len(),
        };
        for (child, style) in styles.by_ref().take(count).enumerate() {
            let member = if matches!(item, Row::Group { .. }) {
                child + 1
            } else {
                0
            };
            style.color = Some([row as u8, member as u8, 0]);
        }
    }
    recipe
        .stack()
        .prepare_with_styles(Vec3::ZERO, recipe.mirrors, &recipe.styles)
}

#[derive(Clone, Copy)]
struct Field {
    d: f32,
    owner: Option<Selection>,
}

impl Field {
    const EMPTY: Self = Self {
        d: f32::INFINITY,
        owner: None,
    };

    // A blend has no unique author. Use the dominant side of the join,
    // resolving exact ties in favor of the later edit.
    fn join(self, rhs: Self, width: f32, profile: BlendProfile) -> Self {
        let mut result = if self.d < rhs.d { self } else { rhs };
        let overlap = width - (self.d - rhs.d).abs();
        if overlap > 0. {
            result.d -= match profile {
                BlendProfile::Smooth => 0.25 * overlap * (overlap / width),
                BlendProfile::Chamfer => 0.5 * overlap,
            };
        }
        result
    }

    fn flipped(self) -> Self {
        Self { d: -self.d, ..self }
    }

    fn apply(self, other: Self, op: Operation, width: f32, profile: BlendProfile) -> Self {
        let cut = |offset| {
            self.flipped()
                .join(
                    Self {
                        d: other.d - offset,
                        ..other
                    },
                    width,
                    profile,
                )
                .flipped()
        };
        match op {
            Operation::Add => self.join(other, width, profile),
            Operation::Subtract | Operation::Push { .. } => cut(op.clearance()),
            Operation::Intersect => self
                .flipped()
                .join(other.flipped(), width, profile)
                .flipped(),
            Operation::RetainedPush { gap } => {
                let socket = if gap > 0. { cut(gap) } else { self };
                socket.join(other, 0., profile)
            }
            Operation::Emboss { height } => {
                let d = self.join(other, width, profile).d.max(self.d - height);
                if d < self.d {
                    Self { d, ..other }
                } else {
                    self
                }
            }
            Operation::Engrave { depth } => {
                let d = cut(0.).d.min(self.d + depth);
                if d > self.d {
                    Self { d, ..other }
                } else {
                    self
                }
            }
            // Shell has no spatial carrier. Both walls belong to the source.
            Operation::Shell { thickness } if thickness > 0. => Self {
                d: self.d.max(-self.d - thickness),
                ..self
            },
            Operation::Shell { .. } => self,
        }
    }
}

fn symmetric(point: Vec3, symmetry: OperandSymmetry, sample: impl Fn(Vec3) -> Field) -> Field {
    let mut result = sample(point);
    for copy in 1..symmetry.copies() {
        let other = sample(symmetry.sample(point, Vec3::ZERO, copy));
        result = match symmetry {
            OperandSymmetry::Mirror { width, profile, .. } => result.join(other, width, profile),
            _ => result.join(other, 0., BlendProfile::Smooth),
        };
    }
    result
}

impl Scene {
    pub fn new(project: &Project) -> Self {
        let stack = tagged_stack(project);
        let bounds = if project.requires_sampling() {
            project.recipe().bounds()
        } else {
            stack.bounds(Aabb::EMPTY)
        };
        Self { stack, bounds }
    }

    fn span(&self, mut field: Field, range: std::ops::Range<usize>, point: Vec3) -> Field {
        for index in range {
            let style = self.stack.styles[index];
            if style.paint_only {
                continue;
            }
            let p = &self.stack.shapes[index].0;
            let [row, member, _] = style.color.expect("tagged shape");
            let owner = Some(Selection(row.into(), usize::from(member).checked_sub(1)));
            let operand = symmetric(point, p.symmetry, |sample| Field {
                d: distance::distance(&self.stack, index, sample),
                owner,
            });
            field = field.apply(operand, p.operation, p.blend, p.blend_profile);
        }
        field
    }

    fn sample(&self, point: Vec3, base: Field) -> Field {
        let mut field = base;
        let mut next = 0;
        for group in &self.stack.groups {
            field = self.span(field, next..group.start, point);
            next = group.end;
            if group.style.paint_only {
                continue;
            }
            let operand = symmetric(point, group.symmetry, |sample| {
                self.span(Field::EMPTY, group.start..group.end, sample)
            });
            field = field.apply(operand, group.operation, group.blend, group.blend_profile);
        }
        self.span(field, next..self.stack.shapes.len(), point)
    }

    pub fn trace(&self, origin: Vec3, direction: Vec3, pixel: f32) -> Option<Selection> {
        let bounds = self.bounds;
        if bounds.is_empty() {
            return None;
        }
        let mut t = bounds.ray_entry(origin, direction.recip())?;
        let end = t + bounds.extent().length();
        let epsilon = (0.25 * pixel).clamp(1e-6, 0.001);
        for _ in 0..256 {
            let hit = self.sample(origin + direction * t, Field::EMPTY);
            if hit.d.abs() < epsilon {
                return hit.owner;
            }
            t += hit.d.abs();
            if !t.is_finite() || t > end {
                break;
            }
        }
        None
    }

    // For mesh bases and volume strokes, the displayed contour determines
    // visibility. Only claim a boundary near an editable surface. Probe both
    // possible signs of the immutable base to include subtractive walls.
    pub fn on_mesh(&self, point: Vec3, resolution: u32) -> Option<Selection> {
        let tolerance = self.bounds.extent().max_element() / resolution as f32;
        [Field::EMPTY, Field::EMPTY.flipped()]
            .into_iter()
            .map(|base| self.sample(point, base))
            .filter(|f| f.owner.is_some() && f.d.abs() <= tolerance)
            .min_by(|a, b| a.d.abs().total_cmp(&b.d.abs()))?
            .owner
    }
}

#[cfg(test)]
mod tests;
