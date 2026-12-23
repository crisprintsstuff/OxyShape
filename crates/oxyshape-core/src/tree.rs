//! Editor addresses describe a path of sibling indices in a snapshot.
//! Only compilation produces engine group indices and primitive ranges.
use super::*;
use sdf::{GroupTransform, MAX_GROUP_DEPTH};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub struct RowPath {
    // Zero-padded indices sort in stack order. Depth puts a header before
    // any descendants whose remaining indices are all zero.
    indices: [usize; MAX_GROUP_DEPTH + 1],
    depth: usize,
}

impl RowPath {
    pub fn root(index: usize) -> Self {
        let mut indices = [0; MAX_GROUP_DEPTH + 1];
        indices[0] = index;
        Self { indices, depth: 0 }
    }
    pub fn new(row: usize, member: Option<usize>) -> Self {
        let root = Self::root(row);
        member.map_or(root, |i| root.child(i))
    }
    pub fn child(mut self, index: usize) -> Self {
        self.depth += 1;
        self.sibling(index)
    }
    pub fn sibling(mut self, index: usize) -> Self {
        self.indices[self.depth] = index;
        self
    }
    pub fn index(self) -> usize {
        self.indices[self.depth]
    }
    pub fn top(self) -> usize {
        self.indices[0]
    }
    pub fn parent(mut self) -> Option<Self> {
        if self.depth == 0 {
            return None;
        }
        self.indices[self.depth] = 0;
        self.depth -= 1;
        Some(self)
    }
    pub fn contains(self, other: Self) -> bool {
        self.depth <= other.depth && self.indices[..=self.depth] == other.indices[..=self.depth]
    }
    pub fn ancestors(self) -> impl Iterator<Item = Self> {
        std::iter::successors(self.parent(), |a| a.parent())
    }
    pub fn siblings(self, p: &Project) -> Option<&Vec<Row>> {
        let mut rows = &p.rows;
        for &i in &self.indices[..self.depth] {
            let Row::Group { members, .. } = rows.get(i)? else {
                return None;
            };
            rows = members;
        }
        Some(rows)
    }
    pub fn siblings_mut(self, p: &mut Project) -> Option<&mut Vec<Row>> {
        let mut rows = &mut p.rows;
        for &i in &self.indices[..self.depth] {
            let Row::Group { members, .. } = rows.get_mut(i)? else {
                return None;
            };
            rows = members;
        }
        Some(rows)
    }
    pub fn get(self, p: &Project) -> Option<&Row> {
        self.siblings(p)?.get(self.index())
    }
    pub fn get_mut(self, p: &mut Project) -> Option<&mut Row> {
        self.siblings_mut(p)?.get_mut(self.index())
    }
    pub fn transform(self, p: &Project) -> GroupTransform {
        let mut world = GroupTransform::IDENTITY;
        let mut rows = &p.rows;
        for &i in &self.indices[..self.depth] {
            let Some(Row::Group { group, members, .. }) = rows.get(i) else {
                break;
            };
            world = world.child(*group);
            rows = members;
        }
        world
    }
    pub fn has_geometry(self, p: &Project) -> bool {
        std::iter::once(self).chain(self.ancestors()).all(|id| {
            id.get(p)
                .is_some_and(|r| !matches!(r.operation(), Operation::Shell { .. }))
        })
    }

    /// Place a group's rotation and scaling origin in world space while
    /// preserving its transform for every member, including disabled ones.
    pub fn set_group_pivot(self, project: &mut Project, world: Vec3) -> bool {
        if !world.is_finite() || !self.has_geometry(project) {
            return false;
        }
        let parent = self.transform(project);
        let mut next = project.clone();
        let Some(Row::Group { group, .. }) = self.get_mut(&mut next) else {
            return false;
        };
        // A member maps to center + rotation * ((point - pivot) * scale).
        // Cancel the center displacement in the group's own coordinates.
        if world == parent.point(group.center) {
            return true;
        }
        let center = parent.pivot + parent.inverse_delta(world - parent.center);
        group.pivot += group.rotation().conjugate() * (center - group.center) / group.scale;
        group.center = center;
        if !next.valid() {
            return false;
        }
        *project = next;
        true
    }

    pub fn insert(self, p: &mut Project, row: Row) -> Option<Self> {
        let mut next = p.clone();
        let rows = self.siblings_mut(&mut next)?;
        if self.index() > rows.len() {
            return None;
        }
        rows.insert(self.index(), row);
        if !next.valid() {
            return None;
        }
        *p = next;
        Some(self)
    }

    pub fn duplicate(self, p: &mut Project) -> Option<Self> {
        self.sibling(self.index() + 1)
            .insert(p, self.get(p)?.clone())
    }

    pub fn can_group(self, p: &Project) -> bool {
        self.can_group_with(p, self.sibling(self.index() + 1))
    }

    pub fn can_group_with(self, p: &Project, other: Self) -> bool {
        if self.parent() != other.parent() || self == other {
            return false;
        }
        let (Some(a), Some(b)) = (self.get(p), other.get(p)) else {
            return false;
        };
        let first = if self.index() < other.index() { a } else { b };
        !matches!(first.operation(), Operation::Shell { .. })
            && self.depth + a.height().max(b.height()) < MAX_GROUP_DEPTH
    }

    /// Wrap siblings with an identity transform. Lift the seed's Boolean
    /// operation to the new header, keeping its local subtree intact.
    pub fn group(self, p: &mut Project) -> bool {
        self.group_range(p, 2)
    }

    /// Wrap consecutive siblings in one group without intermediate headers.
    pub fn group_range(self, p: &mut Project, count: usize) -> bool {
        let Some(end) = self.index().checked_add(count) else {
            return false;
        };
        if count < 2
            || self.siblings(p).is_none_or(|rows| end > rows.len())
            || !(self.index() + 1..end).all(|i| self.can_group_with(p, self.sibling(i)))
        {
            return false;
        }
        let mut next = p.clone();
        let rows = self.siblings_mut(&mut next).unwrap();
        let mut members: Vec<_> = rows.drain(self.index()..end).collect();
        let (center, operation, blend, profile, edge, style) = match &mut members[0] {
            Row::Shape {
                primitive: v,
                style,
                ..
            } => (
                v.center,
                &mut v.operation,
                &mut v.blend,
                &mut v.blend_profile,
                &mut v.relief_edge,
                style,
            ),
            Row::Group {
                group: v, style, ..
            } => (
                v.center,
                &mut v.operation,
                &mut v.blend,
                &mut v.blend_profile,
                &mut v.relief_edge,
                style,
            ),
        };
        let group = Group {
            operation: std::mem::replace(operation, Operation::Add),
            blend: std::mem::take(blend),
            blend_profile: std::mem::replace(profile, BlendProfile::Smooth),
            relief_edge: edge.take(),
            ..Group::new(0, 0, center)
        };
        let paint_only = std::mem::take(&mut style.paint_only);
        rows.insert(
            self.index(),
            Row::Group {
                group,
                members,
                name: None,
                array: None,
                mirror: None,
                style: OperandStyle {
                    paint_only,
                    color: None,
                },
            },
        );
        if !next.valid() {
            return false;
        }
        *p = next;
        true
    }

    pub fn promote(self, p: &mut Project) -> Option<Self> {
        let parent = self.parent()?;
        let mut next = p.clone();
        let Row::Group { group, members, .. } = parent.get_mut(&mut next)? else {
            return None;
        };
        let mut row = members.get(self.index())?.clone();
        match &mut row {
            Row::Shape {
                primitive, array, ..
            } => *primitive = promote_shape(*group, *primitive, *array),
            Row::Group { group: child, .. } => {
                let rotation = group.rotation() * child.rotation();
                child.center = group.to_world(child.center);
                child.scale *= group.scale;
                if group.degrees != Vec3::ZERO {
                    child.degrees = euler_degrees(rotation);
                }
                child.blend *= group.scale;
                // Use the engine's displacement scaling for relief, Push and Shell.
                let mut carrier =
                    Primitive::new(Shape::Sphere { radius: 1. }, Vec3::ZERO, child.operation);
                carrier.relief_edge = child.relief_edge;
                let scaled = group.transform_shape(carrier).0;
                child.operation = scaled.operation;
                child.relief_edge = scaled.relief_edge;
            }
        }
        members.remove(self.index());
        let empty = members.is_empty();
        let rows = parent.siblings_mut(&mut next)?;
        let index = parent.index() + usize::from(!empty);
        if empty {
            rows.remove(index);
        }
        rows.insert(index, row);
        if !next.valid() {
            return None;
        }
        *p = next;
        Some(parent.sibling(index))
    }
}

fn euler_degrees(q: glam::Quat) -> Vec3 {
    let (z, y, x) = q.to_euler(EulerRot::ZYX);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
        .clamp(Vec3::splat(-180.), Vec3::splat(180.))
}

fn promote_shape(group: Group, original: Primitive, array: Option<LinearArray>) -> Primitive {
    let (mut primitive, rotation) = group.transform_shape(original);
    if matches!(primitive.operation, Operation::Shell { .. }) {
        // Only thickness is meaningful for a Shell carrier.
        primitive = Primitive {
            operation: primitive.operation,
            ..original
        };
    } else if group.degrees != Vec3::ZERO
        && let Some(degrees) = rotation_degrees_mut(&mut primitive, array)
    {
        *degrees = if matches!(original.shape, Shape::Sphere { .. }) {
            group.degrees
        } else {
            euler_degrees(rotation)
        };
    }
    primitive
}

/// A sphere has no rotation field. Only when orientation matters, use an
/// equivalent zero-length capsule to retain its scale and local array axes.
pub fn rotation_degrees_mut(
    primitive: &mut Primitive,
    array: Option<LinearArray>,
) -> Option<&mut Vec3> {
    if let Shape::Sphere { radius } = primitive.shape
        && (primitive.local_scale.min_element() != primitive.local_scale.max_element()
            || array.is_some_and(|a| a.space == ArraySpace::Local))
    {
        primitive.shape = Shape::Capsule {
            radius,
            length: 0.0,
            degrees: Vec3::ZERO,
        };
    }
    primitive.shape.degrees_mut()
}

impl Row {
    pub fn members(&self) -> &[Row] {
        match self {
            Self::Shape { .. } => &[],
            Self::Group { members, .. } => members,
        }
    }
    pub fn operation(&self) -> Operation {
        match self {
            Self::Shape { primitive, .. } => primitive.operation,
            Self::Group { group, .. } => group.operation,
        }
    }
    pub fn primitive(&self) -> Option<&Primitive> {
        match self {
            Self::Shape { primitive, .. } => Some(primitive),
            _ => None,
        }
    }
    pub fn primitive_mut(&mut self) -> Option<&mut Primitive> {
        match self {
            Self::Shape { primitive, .. } => Some(primitive),
            _ => None,
        }
    }
    pub fn style_mut(&mut self) -> &mut OperandStyle {
        match self {
            Self::Shape { style, .. } | Self::Group { style, .. } => style,
        }
    }
    pub fn mirror_mut(&mut self) -> &mut Option<MirrorPlane> {
        match self {
            Self::Shape { mirror, .. } | Self::Group { mirror, .. } => mirror,
        }
    }
    pub fn symmetry(&self) -> OperandSymmetry {
        match self {
            Self::Shape {
                primitive, mirror, ..
            } => operand_symmetry(primitive.symmetry, *mirror),
            Self::Group { group, mirror, .. } => operand_symmetry(group.symmetry, *mirror),
        }
    }
    pub fn enabled(&self) -> bool {
        match self {
            Self::Shape { primitive, .. } => primitive.enabled,
            Self::Group { group, .. } => group.enabled,
        }
    }
    fn height(&self) -> usize {
        match self {
            Self::Shape { .. } => 0,
            Self::Group { members, .. } => 1 + members.iter().map(Row::height).max().unwrap_or(0),
        }
    }
    pub(super) fn valid_tree(&self, depth: usize) -> bool {
        match self {
            Self::Shape { primitive, .. } => primitive.array.is_none(),
            Self::Group { group, members, .. } => {
                depth < MAX_GROUP_DEPTH
                    && group.parent.is_none()
                    && group.array.is_none()
                    && !members.is_empty()
                    && members.iter().all(|m| m.valid_tree(depth + 1))
            }
        }
    }
}

impl Project {
    pub fn nested(&self) -> bool {
        self.rows
            .iter()
            .any(|row| row.members().iter().any(|m| matches!(m, Row::Group { .. })))
    }
    /// Paths align with the unexpanded source arrays in the shared recipe.
    pub fn paths(&self) -> (Vec<RowPath>, Vec<RowPath>) {
        fn visit(
            rows: &[Row],
            parent: Option<RowPath>,
            shapes: &mut Vec<RowPath>,
            groups: &mut Vec<RowPath>,
        ) {
            for (i, row) in rows.iter().enumerate() {
                let id = parent.map_or_else(|| RowPath::root(i), |p| p.child(i));
                match row {
                    Row::Shape { .. } => shapes.push(id),
                    Row::Group { members, .. } => {
                        groups.push(id);
                        visit(members, Some(id), shapes, groups)
                    }
                }
            }
        }
        let (mut shapes, mut groups) = (Vec::new(), Vec::new());
        visit(&self.rows, None, &mut shapes, &mut groups);
        (shapes, groups)
    }
}

// Keep the original flattened member encoding for shapes, including on
// the Blender link. A nested header uses the same object as a root group.
pub(super) mod children {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error, ser::SerializeSeq};
    pub fn serialize<S: Serializer>(rows: &[Row], s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(rows.len()))?;
        for row in rows {
            match row {
                Row::Shape {
                    primitive,
                    array,
                    style,
                    name,
                    mirror,
                } => seq.serialize_element(&FlatMember {
                    primitive: *primitive,
                    array: *array,
                    style: *style,
                    name: name.clone(),
                    mirror: *mirror,
                })?,
                Row::Group { .. } => seq.serialize_element(row)?,
            }
        }
        seq.end()
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Row>, D::Error> {
        let values = Vec::<serde_json::Value>::deserialize(d)?;
        // Inspect the buffered member objects before recursively decoding
        // them. Reject extra wrappers even when they contain a single leaf.
        fn bounded(rows: &[serde_json::Value], depth: usize) -> bool {
            rows.len() <= MAX_SHAPES
                && rows.iter().all(|v| {
                    if v.get("group").is_some() || v.get("members").is_some() {
                        depth < MAX_GROUP_DEPTH
                            && v["type"] == "group"
                            && v["members"]
                                .as_array()
                                .is_some_and(|children| bounded(children, depth + 1))
                    } else {
                        v.get("type").is_none()
                    }
                })
        }
        if !bounded(&values, 1) {
            return Err(D::Error::custom("Invalid or excessively deep SDF group"));
        }
        values
            .into_iter()
            .map(|v| {
                if v.get("type").is_some() {
                    if v["type"] != "group" || v.get("shape").is_some() {
                        return Err(D::Error::custom("Invalid subgroup"));
                    }
                    return serde_json::from_value(v).map_err(D::Error::custom);
                }
                let FlatMember {
                    primitive,
                    array,
                    name,
                    style,
                    mirror,
                } = serde_json::from_value(v).map_err(D::Error::custom)?;
                Ok(Row::Shape {
                    primitive,
                    array,
                    name,
                    style,
                    mirror,
                })
            })
            .collect()
    }
}
