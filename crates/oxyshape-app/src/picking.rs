//! Attribute a single pointer ray to the editable row that supplies the
//! visible boundary. Never read back the viewport or change the render recipe.
mod distance;

use crate::editor::Selection;
use glam::Vec3;
use oxyshape_core::{
    Aabb, Project,
    sdf::{BlendProfile, OperandSymmetry, Operation, PreparedStack, ReliefEdge},
};

pub struct Scene {
    stack: PreparedStack,
    sources: Vec<Selection>,
    bounds: Aabb,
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

    // Intersect the blended footprint with the offset surface. Even when
    // the cap wins, a displaced surface belongs to the stamp.
    fn relief(
        self,
        stamp: Self,
        amount: f32,
        width: f32,
        profile: BlendProfile,
        edge: Option<ReliefEdge>,
    ) -> Self {
        if amount == 0. {
            return self;
        }
        let side = self.join(stamp, width, profile);
        let cap = Self {
            d: self.d - amount,
            ..self
        };
        let edge = edge.unwrap_or_default();
        let d = -side
            .flipped()
            .join(cap.flipped(), edge.width.min(amount), edge.profile)
            .d;
        if d < self.d {
            Self { d, ..stamp }
        } else {
            self
        }
    }

    fn apply(
        self,
        other: Self,
        op: Operation,
        width: f32,
        profile: BlendProfile,
        edge: Option<ReliefEdge>,
    ) -> Self {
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
            Operation::Emboss { height } => self.relief(other, height, width, profile, edge),
            Operation::Engrave { depth } => self
                .flipped()
                .relief(other, depth, width, profile, edge)
                .flipped(),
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
        let recipe = project.recipe();
        let stack = recipe
            .stack()
            .prepare_with_styles(Vec3::ZERO, recipe.mirrors, &recipe.styles);
        let sources = project.paths().0;
        let bounds = if project.requires_sampling() {
            recipe.bounds()
        } else {
            stack.bounds(Aabb::EMPTY)
        };
        Self {
            stack,
            sources,
            bounds,
        }
    }

    fn span(&self, mut field: Field, range: std::ops::Range<usize>, point: Vec3) -> Field {
        for index in range {
            let style = self.stack.styles[index];
            if style.paint_only {
                continue;
            }
            let p = &self.stack.shapes[index].0;
            let owner = Some(self.sources[self.stack.sources.shapes[index].index]);
            let operand = symmetric(point, p.symmetry, |sample| Field {
                d: distance::distance(&self.stack, index, sample),
                owner,
            });
            field = field.apply(
                operand,
                p.operation,
                p.blend,
                p.blend_profile,
                p.relief_edge,
            );
        }
        field
    }

    fn sample(&self, point: Vec3, base: Field) -> Field {
        self.level(
            point,
            base,
            0..self.stack.shapes.len(),
            0..self.stack.groups.len(),
        )
    }

    fn level(
        &self,
        point: Vec3,
        mut field: Field,
        shapes: std::ops::Range<usize>,
        groups: std::ops::Range<usize>,
    ) -> Field {
        let mut next = shapes.start;
        let mut i = groups.start;
        while i < groups.end {
            let group = &self.stack.groups[i];
            let children = i + 1..self.stack.subtree_end(i);
            i = children.end;
            field = self.span(field, next..group.start, point);
            next = group.end;
            if group.style.paint_only {
                continue;
            }
            let operand = symmetric(point, group.symmetry, |sample| {
                self.level(
                    sample,
                    Field::EMPTY,
                    group.start..group.end,
                    children.clone(),
                )
            });
            field = field.apply(
                operand,
                group.operation,
                group.blend,
                group.blend_profile,
                group.relief_edge,
            );
        }
        self.span(field, next..shapes.end, point)
    }

    pub fn trace(&self, origin: Vec3, direction: Vec3, pixel: f32) -> Option<Selection> {
        self.hit(origin, direction, (0.25 * pixel).clamp(1e-6, 0.001))
            .map(|(_, id)| id)
    }

    pub fn hit(&self, origin: Vec3, direction: Vec3, epsilon: f32) -> Option<(Vec3, Selection)> {
        let bounds = self.bounds;
        if bounds.is_empty() {
            return None;
        }
        let mut t = bounds.ray_entry(origin, direction.recip())?;
        let end = t + bounds.extent().length();
        for _ in 0..256 {
            let point = origin + direction * t;
            let hit = self.sample(point, Field::EMPTY);
            if hit.d.abs() < epsilon {
                return Some((point, hit.owner?));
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
