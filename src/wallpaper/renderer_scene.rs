//! 场景壁纸格式（T-M5-07）与渲染计划（T-M5-08）。
//!
//! 格式是**自己定的**，不复刻 Wallpaper Engine 的 `scene.pkg`：
//! 那个包是二进制 + 私有编码，反向工程等于重写引擎。
//!
//! 支持的图层：`image / video / text / shape / particle`，
//! 粒子四种行为：`float / rain / snow / orbit`。
//! **明确不支持**：3D 模型、自定义着色器、音频响应。

use serde::{Deserialize, Serialize};

pub const SCENE_VERSION: u32 = 1;
pub const MAX_LAYERS: usize = 64;
pub const MAX_PARTICLES: u32 = 5000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    fn ok(&self) -> bool {
        self.width > 0.0 && self.height > 0.0 && self.width <= 16_384.0 && self.height <= 16_384.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MouseCfg {
    #[serde(default)]
    pub parallax: bool,
    #[serde(default = "half")]
    pub strength: f64,
}

fn half() -> f64 {
    0.5
}

impl Default for MouseCfg {
    fn default() -> Self {
        Self {
            parallax: false,
            strength: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

/// 一条属性动画。`property` 走白名单，避免前端把它当任意 CSS 键用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    pub property: String,
    pub from: f64,
    pub to: f64,
    pub duration: u64,
    #[serde(default)]
    pub delay: u64,
    #[serde(default)]
    pub easing: Easing,
    #[serde(default)]
    pub repeat: bool,
}

pub const ANIMATABLE: [&str; 8] = [
    "opacity", "x", "y", "scale", "rotate", "blur", "width", "height",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageLayer {
    pub src: String,
    #[serde(default)]
    pub position: Option<(f64, f64)>,
    #[serde(default)]
    pub size: Option<(f64, f64)>,
    #[serde(default)]
    pub animation: Vec<Animation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoLayer {
    pub src: String,
    #[serde(default)]
    pub position: Option<(f64, f64)>,
    #[serde(default)]
    pub size: Option<(f64, f64)>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub looping: bool,
    #[serde(default)]
    pub animation: Vec<Animation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextLayer {
    pub text: String,
    #[serde(default)]
    pub position: Option<(f64, f64)>,
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub animation: Vec<Animation>,
}

fn default_font_size() -> f64 {
    48.0
}

fn default_color() -> String {
    "#ffffff".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShapeLayer {
    /// rect / circle / line
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default)]
    pub position: Option<(f64, f64)>,
    #[serde(default = "default_shape_size")]
    pub size: (f64, f64),
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub radius: f64,
    #[serde(default)]
    pub animation: Vec<Animation>,
}

fn default_shape() -> String {
    "rect".into()
}

fn default_shape_size() -> (f64, f64) {
    (200.0, 200.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParticleBehavior {
    #[default]
    Float,
    Rain,
    Snow,
    Orbit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticleLayer {
    /// 纹理名（可空 = 画点）
    #[serde(default)]
    pub texture: String,
    #[serde(default = "default_count")]
    pub count: u32,
    #[serde(default)]
    pub behavior: ParticleBehavior,
    /// 视差系数 0–1
    #[serde(default)]
    pub parallax: f64,
    #[serde(default = "default_particle_speed")]
    pub speed: f64,
    #[serde(default = "default_particle_size")]
    pub size: f64,
    #[serde(default = "default_particle_color")]
    pub color: String,
}

fn default_count() -> u32 {
    100
}

fn default_particle_speed() -> f64 {
    1.0
}

fn default_particle_size() -> f64 {
    2.0
}

fn default_particle_color() -> String {
    "#ffffff".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Layer {
    Image(ImageLayer),
    Video(VideoLayer),
    Text(TextLayer),
    Shape(ShapeLayer),
    Particle(ParticleLayer),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    #[serde(default = "default_version")]
    pub version: u32,
    pub size: Size,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub mouse: MouseCfg,
}

fn default_version() -> u32 {
    SCENE_VERSION
}

impl Scene {
    /// 校验规则集中在这里，解析与加载都走它，避免两处判断不一致。
    pub fn validate(&self) -> Result<(), String> {
        if self.version != SCENE_VERSION {
            return Err(format!(
                "场景版本 {} 不受支持（当前只认 {SCENE_VERSION}）",
                self.version
            ));
        }
        if !self.size.ok() {
            return Err(format!(
                "画布尺寸非法：{}×{}",
                self.size.width, self.size.height
            ));
        }
        if self.layers.is_empty() {
            return Err("场景至少要有一个图层".into());
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(format!(
                "图层数 {} 超过上限 {MAX_LAYERS}",
                self.layers.len()
            ));
        }
        for (i, layer) in self.layers.iter().enumerate() {
            self.check_layer(i, layer)?;
        }
        if self.mouse.strength < 0.0 || self.mouse.strength > 2.0 {
            return Err("mouse.strength 需在 0–2 之间".into());
        }
        Ok(())
    }

    fn check_layer(&self, i: usize, layer: &Layer) -> Result<(), String> {
        match layer {
            Layer::Image(l) => {
                if l.src.trim().is_empty() {
                    return Err(format!("第 {i} 层：image.src 不能为空"));
                }
                check_anims(i, &l.animation)?;
            }
            Layer::Video(l) => {
                if l.src.trim().is_empty() {
                    return Err(format!("第 {i} 层：video.src 不能为空"));
                }
                check_anims(i, &l.animation)?;
            }
            Layer::Text(l) => {
                if l.text.is_empty() {
                    return Err(format!("第 {i} 层：text.text 不能为空"));
                }
                if l.font_size <= 0.0 || l.font_size > 1024.0 {
                    return Err(format!("第 {i} 层：font_size 越界"));
                }
                check_anims(i, &l.animation)?;
            }
            Layer::Shape(l) => {
                if !["rect", "circle", "line"].contains(&l.shape.as_str()) {
                    return Err(format!("第 {i} 层：不支持的 shape «{}»", l.shape));
                }
                check_anims(i, &l.animation)?;
            }
            Layer::Particle(l) => {
                if l.count > MAX_PARTICLES {
                    return Err(format!(
                        "第 {i} 层：粒子数 {} 超过上限 {MAX_PARTICLES}",
                        l.count
                    ));
                }
                if !(0.0..=1.0).contains(&l.parallax) {
                    return Err(format!("第 {i} 层：parallax 需在 0–1 之间"));
                }
            }
        }
        Ok(())
    }
}

fn check_anims(i: usize, anims: &[Animation]) -> Result<(), String> {
    for a in anims {
        if !ANIMATABLE.contains(&a.property.as_str()) {
            return Err(format!(
                "第 {i} 层：属性 «{}» 不可动画（可用：{}）",
                a.property,
                ANIMATABLE.join("/")
            ));
        }
        if a.duration == 0 {
            return Err(format!("第 {i} 层：动画 duration 必须 ≥ 1ms"));
        }
    }
    Ok(())
}

pub fn parse(json: &str) -> Result<Scene, String> {
    let scene: Scene =
        serde_json::from_str(json).map_err(|e| format!("场景 JSON 解析失败：{e}"))?;
    scene.validate()?;
    Ok(scene)
}

/// 从文件读取并解析（`.scene`/`.json`）。
pub fn load_file(path: &str) -> Result<Scene, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("读取场景失败：{e}"))?;
    parse(&text)
}

/// 内置示例：验收「定义并加载一个场景」用它，也当格式文档。
pub const EXAMPLE: &str = r##"{
  "version": 1,
  "size": { "width": 1920, "height": 1080 },
  "layers": [
    {
      "type": "shape",
      "shape": "rect",
      "size": [1920, 1080],
      "color": "#0b1020",
      "animation": [
        { "property": "opacity", "from": 0, "to": 1, "duration": 800, "easing": "easeOut" }
      ]
    },
    {
      "type": "particle",
      "count": 300,
      "behavior": "snow",
      "parallax": 0.3,
      "speed": 1.2,
      "size": 2.5,
      "color": "#cfe3ff"
    },
    {
      "type": "text",
      "text": "Desop",
      "position": [120, 880],
      "font_size": 96,
      "color": "#ffffff",
      "animation": [
        { "property": "opacity", "from": 0, "to": 1, "duration": 1200, "delay": 300 }
      ]
    }
  ],
  "mouse": { "parallax": true, "strength": 0.5 }
}"##;

pub fn example() -> Result<Scene, String> {
    parse(EXAMPLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_scene_is_valid() {
        let s = example().expect("内置示例必须合法");
        assert_eq!(s.version, SCENE_VERSION);
        assert_eq!(s.layers.len(), 3);
        assert!(s.mouse.parallax);
    }

    #[test]
    fn wrong_version_is_rejected() {
        let json = r#"{ "version": 2, "size": {"width":10,"height":10},
            "layers": [{"type":"shape","shape":"rect"}] }"#;
        let err = parse(json).unwrap_err();
        assert!(err.contains("版本"), "{err}");
    }

    #[test]
    fn empty_layers_rejected() {
        let json = r#"{ "version":1, "size":{"width":10,"height":10}, "layers":[] }"#;
        assert!(parse(json).unwrap_err().contains("至少"));
    }

    #[test]
    fn unknown_property_rejected() {
        let json = r#"{ "version":1, "size":{"width":10,"height":10}, "layers":[
            {"type":"text","text":"hi","animation":[
                {"property":"transform","from":0,"to":1,"duration":100}]}] }"#;
        let err = parse(json).unwrap_err();
        assert!(err.contains("不可动画"), "{err}");
    }

    #[test]
    fn particle_count_capped() {
        let json = format!(
            r#"{{ "version":1, "size":{{"width":10,"height":10}}, "layers":[
                {{"type":"particle","count":{}}}] }}"#,
            MAX_PARTICLES + 1
        );
        assert!(parse(&json).unwrap_err().contains("粒子数"));
    }

    #[test]
    fn shape_kind_whitelisted() {
        let json = r#"{ "version":1, "size":{"width":10,"height":10}, "layers":[
            {"type":"shape","shape":"triangle"}] }"#;
        assert!(parse(json).unwrap_err().contains("shape"));
    }

    #[test]
    fn zero_duration_rejected() {
        let json = r#"{ "version":1, "size":{"width":10,"height":10}, "layers":[
            {"type":"text","text":"x","animation":[
                {"property":"opacity","from":0,"to":1,"duration":0}]}] }"#;
        assert!(parse(json).unwrap_err().contains("duration"));
    }
}
