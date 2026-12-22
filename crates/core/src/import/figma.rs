pub struct Imported {
    pub text: String,
    pub pages: usize,
    pub frames: usize,
    pub nodes: usize,
    pub warnings: Vec<String>,
}

pub fn to_up(json: &str) -> Result<Imported, String> {
    let _: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {}", e))?;
    Err("Figma import is not finished yet".into())
}
