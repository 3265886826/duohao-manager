# 指纹浏览器（AdsPower 同款）方案与路线

目标：Windows、无自动化 API、多环境隔离（独立 profile + 独立代理 + 每环境固定指纹）。

## 选型

| 路线 | 说明 | 结论 |
|---|---|---|
| A. WebView2 + JS 注入（本版） | 在多号管家现有每账号独立 WebView2 profile/代理/时区之上，注入 UA/语言/分辨率/硬件/WebGL 字符串/Canvas 噪声 | **第一版采用**：零新内核、随现有 Actions 构建、立刻可用 |
| B. 开源内核级指纹 Chromium | 如 ShardBrowser、Moltskin、Fury、Aether Nebula 等（2026 年出现的开源 patched-Chromium 项目，C++ 层改指纹） | 完整版方向：审计后把其内核当外部浏览器引擎接入，管理层仍用多号管家；需逐个审计二进制/补丁与许可证，勿直接信任预编译包 |
| C. 自维护 Chromium 分叉 | 自己打补丁跟每月大版本 | 成本最高（单次构建数小时、补丁冲突持续），个人不建议 |

## 第一版已实现（2026-12-24）

- `src-tauri/src/fingerprint.rs`：每环境确定性指纹（由 uuid 种子生成，同一环境永远一致、不同环境不同）：Windows Chrome UA（与 WebviewBuilder UA 一致）、platform、language(s)、屏幕分辨率/DPR、hardwareConcurrency、deviceMemory、WebGL vendor/renderer、Canvas 确定性噪声、webdriver 隐藏。
- 存储：`AccountRecord.fingerprint`（旧数据无此字段自动兼容）；新建账号自动生成（默认**关闭**，不影响现有登录）；编辑账号弹窗可启用/关闭，改动后页面重载生效。
- 隔离：沿用现有每账号独立 WebView2 UserDataFolder + 每账号代理/代理池 + 每账号时区（Windows 走 WebView2 原生接口）。

## 与 AdsPower 完整版的差距

1. JS 注入可被检测：`Object.defineProperty` 痕迹、Worker/iframe 内不一致、Client Hints 头与 JS 值可能不一致、Canvas 噪声只覆盖 toDataURL。
2. 未覆盖：字体列表、AudioContext、WebRTC 真实 IP（靠代理）、TLS/JA3、媒体设备、电池、插件、真实 GPU 参数集。
3. 弹窗（popup）窗口未注入指纹脚本。
4. 无环境分组/批量导入导出/指纹检测页；无内核版本管理。

## 路线

1. v1（本版）：注入层 + 开关，先验证常用站点登录与隔离效果。
2. v2：弹窗注入、Worker 注入、Client Hints 一致性、内置指纹检测页（自测 creepjs/browserscan 类指标并记录）。
3. v3（完整版）：审计开源 patched-Chromium（优先补丁公开、可复现构建的项目），以外部引擎方式接入：每环境启动独立内核进程 + 独立 user-data-dir + 代理参数，管理 UI 复用多号管家；届时 JS 注入层退役。
