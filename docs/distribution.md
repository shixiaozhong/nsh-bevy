# 环境兼容性与本地分发

## 验证范围

| 环境 | 本地覆盖 |
| --- | --- |
| Windows 11 x64，系统构建 26300，AMD Radeon(TM) Graphics，DX12 | NSH Windows 无界面宿主，实际设备渲染及采样。800 × 600 逻辑点的接入样例得到 1000 × 750 像素截图 |
| macOS (Apple Silicon / Metal) 与 Chrome WebGPU (`wasm32`) | NSH macOS 无界面宿主与 Web 无头浏览器，全部 18 组 Playground 用例、设备恢复测试及截图抽检 |
| NSH CLI 0.11.0，nsh-core / nsh-gpu 0.11.0 | 项目本地路径和解压后的本地路径，单画布、同窗双画布、显式重建 |
| Rust 1.100.x，Bevy 0.20.1 | 组件锁文件、原生与 `wasm32` 编译、Clippy、设备切换测试、图形特性 |
| 其他 NSH / Bevy 版本、Linux、移动端、多窗口 | 暂无兼容性结论。真实驱动崩溃后的恢复仍依赖宿主 |

## 一键回归

Windows（PowerShell 7，需配置 MSVC、Windows SDK、NSH 及 Rust 工具链）：

```powershell
.\dev.ps1 verify
```

macOS / POSIX Shell（自动识别目标，或通过 `--target web` 切换 WebGPU）：

```bash
./dev.sh verify
./dev.sh verify --target web --skip-screenshots
```

先执行 nsh check，查找 PATH 上的 tsc 或 NSH 自带的 TypeScript，执行公开接口正反例、格式检查和 Clippy。随后运行 Rust 单元测试、Windows 下的 DX12 设备恢复测试、Playground 的 UI 回归用例和画布像素采样检查（Windows 使用 `verify-*.ps1`，macOS / POSIX 使用 `examples/playground/scripts/verify-screenshots.py`）。失败时脚本抛出错误，原有环境变量会还原。测试图片位于 examples/playground/.nsh。不同显卡的像素不作跨设备比较。重复性能采样另用 `.\dev.ps1 bench` 或 `./dev.sh bench`。

## 生成本地组件包

Windows（PowerShell 7）：

```powershell
.\distribute.ps1 -SmokeTest                   # Windows DX12 消费端冒烟（默认）
.\distribute.ps1 -SmokeTest -Target web       # WebGPU (wasm32) 消费端冒烟
```

macOS / POSIX Shell：

```bash
./distribute.sh --smoke-test                  # macOS 自动使用 --target macos
./distribute.sh --smoke-test --target web     # WebGPU (wasm32) 消费端冒烟
```

脚本只归档 Git 的当前提交。工作区与暂存区改动不会进入包。默认输出到 target 下的全新目录，可通过 `-Destination` / `--destination` 指定新目录，若目录已存在则拒绝写入。每次输出包含以下文件。

- nsh-bevy.zip 只含 Cargo.toml、Cargo.lock、LICENSE、nsh.json 和 src。项目的资产、构建缓存和独立接入工程不随包分发。
- manifest.json 记录源码提交及压缩包的 SHA256，便于传输后用 `Get-FileHash` 或 `shasum -a 256` 复核。哈希用于校验文件一致性。
- nsh-bevy 为已解压的组件根目录。指定 `-SmokeTest` / `--smoke-test` 后，旁边另建一个 consumer 测试目录。脚本在这里运行 `nsh add`、`nsh check` 和对应平台的无界面消费端测试（Windows / macOS / Web），覆盖历史记录、非法文档、三维渲染、标注和拾取。它不修改现有应用。

### 可选 Cargo 特性

`Cargo.toml` 默认开启 `physics`（`bevy_rapier3d`）、`particles`（`bevy_sprinkles`）与 `text3d`（`meshtext` + `bevy/bevy_text` + `bevy/default_font`）。在 Rust 宿主或自定义构建中可按需裁剪（例如 `default-features = false` 或只启用所需特性），减少编译耗时和二进制体积；未启用的组件在场景校验阶段会返回明确提示。

本地接入时将解压目录保存在稳定路径，避免长期引用会被清理的 target 目录。进入使用方项目执行以下命令。

```powershell
nsh add --path C:/nsh-bevy-local/nsh-bevy
nsh check
nsh run --target windows
```

从 `nsh-bevy` 导入公共组件。宿主需要编译原生代码，首次使用可能下载 Cargo 依赖。导出的包不包含第三方依赖缓存和编译后的宿主。项目中的 glTF、贴图与全景图放在宿主 assets 中。脚本不访问 GitHub 私有仓库，不创建标签或发布包。
