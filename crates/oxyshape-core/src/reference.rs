//! Native, view-aligned guides. Never part of a recipe or a mesh.
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

use base64::prelude::*;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

const INPUT_BYTES: u64 = 16 * 1024 * 1024;
const EDGE: u32 = 2048;
pub(crate) const PNG_BUDGET: usize = 24 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandardView {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Isometric,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub image: ReferenceImage,
    /// Center relative to the world origin in screen-right and screen-up model units.
    pub center: [f32; 2],
    pub width: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
}

impl Reference {
    pub const LIMIT: f32 = 100_000.;
    pub const MIN_WIDTH: f32 = 0.001;

    pub(crate) fn valid(&self) -> bool {
        self.center.iter().all(|v| v.abs() <= Self::LIMIT)
            && (Self::MIN_WIDTH..=Self::LIMIT).contains(&self.width)
            && (0.0..=1.0).contains(&self.opacity)
    }
}

// Store one immutable asset across edits, history and background snapshots.
// Neither checking document dirtiness nor switching views needs a decode.
#[derive(Clone)]
pub struct ReferenceImage(Arc<Asset>);

struct Asset {
    pixels: RgbaImage,
    png: Vec<u8>,
}

impl std::fmt::Debug for ReferenceImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ReferenceImage").field(&self.size()).finish()
    }
}

impl PartialEq for ReferenceImage {
    fn eq(&self, other: &Self) -> bool {
        self.same_asset(other) || self.0.png == other.0.png
    }
}

impl ReferenceImage {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut data = Vec::new();
        File::open(path)
            .and_then(|file| file.take(INPUT_BYTES + 1).read_to_end(&mut data))
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > INPUT_BYTES {
            return Err("Choose an image up to 16 MiB.".into());
        }
        let mut image = decode(&data, false)?;
        if image.width().max(image.height()) > EDGE {
            image = image.thumbnail(EDGE, EDGE);
        }
        // Bake orientation, strip metadata (including location) and preserve alpha.
        let pixels = image.into_rgba8();
        let mut png = Vec::new();
        pixels
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(Self(Arc::new(Asset { pixels, png })))
    }

    pub fn same_asset(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn size(&self) -> [usize; 2] {
        let (w, h) = self.0.pixels.dimensions();
        [w as usize, h as usize]
    }

    pub fn rgba(&self) -> &[u8] {
        self.0.pixels.as_raw()
    }

    pub fn storage_bytes(&self) -> usize {
        self.rgba().len() + self.0.png.len()
    }

    pub(crate) fn bytes(&self) -> usize {
        self.0.png.len()
    }
}

fn decode(data: &[u8], embedded: bool) -> Result<DynamicImage, String> {
    let format = match image::guess_format(data) {
        Ok(ImageFormat::Png) => ImageFormat::Png,
        Ok(ImageFormat::Jpeg) if !embedded => ImageFormat::Jpeg,
        _ => return Err("Unsupported reference image. Choose a PNG or JPEG.".into()),
    };
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = Limits::default();
    let edge = if embedded { EDGE } else { 8192 };
    limits.max_image_width = Some(edge);
    limits.max_image_height = Some(edge);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w * h > 24_000_000 {
        return Err("Choose an image up to 24 megapixels.".into());
    }
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    image.apply_orientation(orientation);
    Ok(image)
}

impl Serialize for ReferenceImage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(&self.0.png))
    }
}

impl<'de> Deserialize<'de> for ReferenceImage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.len() > PNG_BUDGET / 3 * 4 {
            return Err(D::Error::custom("Reference image too large."));
        }
        let png = BASE64_STANDARD.decode(text).map_err(D::Error::custom)?;
        let pixels = decode(&png, true).map_err(D::Error::custom)?.into_rgba8();
        Ok(Self(Arc::new(Asset { pixels, png })))
    }
}

// Reject duplicate views before decoding an unbounded sequence of images
// under a single key. Each of the seven slots may be decoded only once.
pub(crate) fn read_views<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<std::collections::BTreeMap<StandardView, Reference>, D::Error> {
    use serde::de::{MapAccess, Visitor};
    use std::collections::BTreeMap;

    struct Views;
    impl<'de> Visitor<'de> for Views {
        type Value = BTreeMap<StandardView, Reference>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("one reference image per standard view")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut views = BTreeMap::new();
            let mut bytes = 0;
            while let Some(view) = map.next_key()? {
                if views.contains_key(&view) {
                    return Err(A::Error::custom("Duplicate reference view."));
                }
                let reference: Reference = map.next_value()?;
                bytes += reference.image.bytes();
                if bytes > PNG_BUDGET || !reference.valid() {
                    return Err(A::Error::custom(
                        "Invalid reference or image budget exceeded.",
                    ));
                }
                views.insert(view, reference);
            }
            Ok(views)
        }
    }
    deserializer.deserialize_map(Views)
}
