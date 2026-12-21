# nsh-bevy

Windows 上的混合型 NSH 组件库。在 TSX 中声明相机、光照和几何体，Bevy 直接渲染到 NSH 的 `gpuView`。库不创建窗口，不调用 `mount`，由宿主应用负责布局和交互。

## 接入现有应用

需要 NSH CLI 0.10.1、Windows x64、DX12 驱动、Rust MSVC 工具链和 Visual Studio C++ Build Tools（含 Windows SDK）。库使用 Bevy 0.20.1。首次接入会编译原生宿主，纯 TSX 热更新无法向旧宿主添加原生渲染器。

在**应用目录**执行，路径指向本仓库根目录。开发期间请保留该目录。

```powershell
nsh add --path C:/nsh-bevy
```

将以下组件放在有高度的容器内，例如全屏的 `<View class="flex-1">`。已有窗口只需挂载一次。

```tsx
import { Box, Camera3D, Canvas3D, DirectionalLight, Sphere } from "nsh-bevy";

export function Scene() {
  return (
    <Canvas3D speed={0.62} onFault={(message) => console.error(message)}>
      <Camera3D position={[4, 3, 7]} />
      <DirectionalLight position={[2, 6, 4]} illuminance={3100} />
      <Box position={[-1, 0, 0]} size={[1.4, 1.4, 1.4]} color="#419FFF" />
      <Sphere position={[1, 0, 0]} radius={0.8} color="#FF7429" />
    </Canvas3D>
  );
}
```

执行 `nsh check` 和 `nsh run --target windows`。无需复制 TSX、修改宿主 Rust 代码或单独添加 `nsh-bevy-native`。如果之前手工接入过旧 Demo，请先移除旧原生依赖和复制的桥接文件，将业务导入改到 `nsh-bevy`，避免重复注册。

## 示例和测试

`examples/playground` 是完整的场景实验室，通过相对路径 `../..` 引用本库。它包含魔方、星轨、峰阵、配色和旋转控制。在仓库根目录使用 PowerShell 7 运行以下命令。

```powershell
.\dev.ps1 check
.\dev.ps1 test
.\dev.ps1 run
```

脚本只在运行期间设置项目内的 Cargo 构建缓存和调试符号选项。也可以进入 `examples/playground` 使用 NSH CLI。Rust 单元测试可在根目录运行 `cargo test --locked`。

用可见窗口验证 DX12 时，保留运行中的示例，另开终端执行以下命令。将端口替换为启动日志中的实际端口。脚本切换模型、配色和旋转状态，检查 27、25、49 个几何体的回调，把截图保存在示例的 `.nsh` 中。

```powershell
Set-Location C:\nsh-bevy\examples\playground
Get-Content -Raw -Encoding utf8 scripts/verify-window.js | nsh test --attach=8790
```

## 包结构和边界

- `Cargo.toml` 定义包名、版本、原生依赖。`nsh.json` 把公共入口 `nsh-bevy` 映射到 `src/index.tsx`。
- `src/index.tsx` 导出组件和 TypeScript 类型，内部导入 `nsh-bevy-native`。`src/lib.rs` 注册 `bevy.scene`。
- `src/renderer.rs` 处理设备匹配、渲染目标和帧调度。`src/graph.rs` 校验场景、同步 ECS 和复用材质。
- [组件参数和设备限制](docs/architecture.md) · [示例交互设计](examples/playground/DESIGN.md)

当前支持范围为 Windows DX12 单画布和本地路径依赖。未发布到远程仓库。暂未验证多画布、设备丢失恢复、Web 或移动端。
