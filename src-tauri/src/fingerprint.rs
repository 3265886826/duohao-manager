//! Per-environment fingerprint profile (AdsPower-style, WebView2 injection tier).
//! Deterministic per account uuid: same environment always presents the same
//! identity; different environments differ. Kernel-level spoofing (Canvas/WebGL
//! readback at C++ level, TLS, fonts) is out of scope for this tier — see
//! docs/fingerprint-browser-plan.md.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FingerprintProfile {
  #[serde(default)]
  pub enabled: bool,
  pub seed: u64,
  pub user_agent: String,
  pub platform: String,
  pub language: String,
  pub languages: Vec<String>,
  pub screen_width: u32,
  pub screen_height: u32,
  pub device_pixel_ratio_x100: u32,
  pub hardware_concurrency: u32,
  pub device_memory_gb: u32,
  pub webgl_vendor: String,
  pub webgl_renderer: String,
}

fn hash64(s: &str) -> u64 {
  // FNV-1a, stable across runs/platforms.
  let mut h: u64 = 0xcbf29ce484222325;
  for b in s.bytes() {
    h ^= b as u64;
    h = h.wrapping_mul(0x100000001b3);
  }
  h
}

const CHROME_VERSIONS: &[&str] = &["131.0.0.0", "132.0.0.0", "133.0.0.0", "134.0.0.0"];
const SCREENS: &[(u32, u32)] = &[
  (1920, 1080), (1536, 864), (1366, 768), (1440, 900), (1600, 900), (2560, 1440),
];
const GPUS: &[(&str, &str)] = &[
  ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) UHD Graphics 630 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
  ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
  ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
  ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon RX 580 Direct3D11 vs_5_0 ps_5_0, D3D11)"),
  ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) Iris(R) Xe Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)"),
];
const LANGS: &[(&str, &[&str])] = &[
  ("zh-CN", &["zh-CN", "zh", "en"]),
  ("en-US", &["en-US", "en"]),
  ("ja-JP", &["ja-JP", "ja", "en"]),
];

impl FingerprintProfile {
  pub fn generate(uuid: &str) -> Self {
    let seed = hash64(uuid);
    let pick = |n: usize, salt: u64| ((seed >> (salt % 56)) as usize) % n;
    let chrome = CHROME_VERSIONS[pick(CHROME_VERSIONS.len(), 0)];
    let (w, h) = SCREENS[pick(SCREENS.len(), 8)];
    let (vendor, renderer) = GPUS[pick(GPUS.len(), 16)];
    let (lang, langs) = LANGS[pick(LANGS.len(), 24)];
    Self {
      enabled: false,
      seed,
      user_agent: format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{chrome} Safari/537.36"
      ),
      platform: "Win32".to_string(),
      language: lang.to_string(),
      languages: langs.iter().map(|s| s.to_string()).collect(),
      screen_width: w,
      screen_height: h,
      device_pixel_ratio_x100: [100, 125, 150][pick(3, 32)],
      hardware_concurrency: [4, 8, 12, 16][pick(4, 40)],
      device_memory_gb: [4, 8, 8, 16][pick(4, 48)],
      webgl_vendor: vendor.to_string(),
      webgl_renderer: renderer.to_string(),
    }
  }

  /// Initialization script run before page scripts. Overrides the JS-visible
  /// surface; values are consistent with the UA set on the WebviewBuilder.
  pub fn build_init_js(&self) -> String {
    let cfg = serde_json::json!({
      "seed": self.seed,
      "ua": self.user_agent,
      "platform": self.platform,
      "language": self.language,
      "languages": self.languages,
      "w": self.screen_width,
      "h": self.screen_height,
      "dpr": self.device_pixel_ratio_x100 as f64 / 100.0,
      "cores": self.hardware_concurrency,
      "mem": self.device_memory_gb,
      "glVendor": self.webgl_vendor,
      "glRenderer": self.webgl_renderer,
    });
    format!(
      r#"(() => {{
  try {{
    const c = {cfg};
    const def = (obj, prop, val) => {{ try {{ Object.defineProperty(obj, prop, {{ get: () => val, configurable: true }}); }} catch (_) {{}} }};
    def(Navigator.prototype, 'userAgent', c.ua);
    def(Navigator.prototype, 'platform', c.platform);
    def(Navigator.prototype, 'language', c.language);
    def(Navigator.prototype, 'languages', Object.freeze([...c.languages]));
    def(Navigator.prototype, 'hardwareConcurrency', c.cores);
    def(Navigator.prototype, 'deviceMemory', c.mem);
    def(Navigator.prototype, 'webdriver', undefined);
    def(Screen.prototype, 'width', c.w);
    def(Screen.prototype, 'height', c.h);
    def(Screen.prototype, 'availWidth', c.w);
    def(Screen.prototype, 'availHeight', c.h - 40);
    def(window, 'devicePixelRatio', c.dpr);
    // Deterministic per-environment canvas noise (stable within environment).
    let s = c.seed >>> 0;
    const rnd = () => {{ s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; }};
    const noise = (data) => {{ for (let i = 0; i < data.length; i += 997) data[i] = (data[i] + (rnd() > 0.5 ? 1 : -1)) & 255; }};
    const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function (...a) {{
      try {{
        const ctx = this.getContext('2d');
        if (ctx && this.width && this.height) {{
          const img = ctx.getImageData(0, 0, this.width, this.height);
          noise(img.data); ctx.putImageData(img, 0, 0);
        }}
      }} catch (_) {{}}
      return origToDataURL.apply(this, a);
    }};
    // WebGL vendor/renderer strings.
    const patchGL = (proto) => {{
      if (!proto) return;
      const orig = proto.getParameter;
      proto.getParameter = function (p) {{
        if (p === 37445) return c.glVendor;
        if (p === 37446) return c.glRenderer;
        return orig.call(this, p);
      }};
    }};
    patchGL(window.WebGLRenderingContext && WebGLRenderingContext.prototype);
    patchGL(window.WebGL2RenderingContext && WebGL2RenderingContext.prototype);
  }} catch (_) {{}}
}})();"#
    )
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn deterministic_and_distinct() {
    let a = FingerprintProfile::generate("uuid-a");
    assert_eq!(a, FingerprintProfile::generate("uuid-a"));
    assert_ne!(a.seed, FingerprintProfile::generate("uuid-b").seed);
    assert!(a.build_init_js().contains("Win32"));
  }
}
