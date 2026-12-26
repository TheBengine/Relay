//! Android asks the person itself before a screen is shared, so there is no
//! list of screens to choose from.
#[derive(Clone, Copy)]
pub struct DisplayInfo {
    pub id: u32,
    pub is_primary: bool,
    pub width: u32,
    pub height: u32,
}
pub struct Screen {
    pub display_info: DisplayInfo,
}
impl Screen {
    pub fn all() -> Result<Vec<Self>, &'static str> {
        Ok(Vec::new())
    }
    pub fn capture(&self) -> Result<image::RgbaImage, &'static str> {
        Err("this screen is gone")
    }
}
