# 应用实验室

在 Windows 项目根目录执行 `.\dev.ps1 run`，选择“应用实验室”。各示例通过 nsh-bevy 公开导出接入。

## 数字孪生与测量

[监控台](../examples/playground/src/Twin.tsx) 每秒模拟泵组状态。点击告警按钮或红点聚焦电机，选择测量显示底座长度和管口角度。

- 将 `createCameraController()` 传给 Canvas3D。第一帧后，`camera.project([x,y,z])` 将世界坐标转换为画布局部逻辑点和反向 Z 深度，视野外返回 null。`camera.unproject([x,y,depth])` 用相同深度还原世界坐标。保留最后一帧投影，解绑后返回 null。
- `Html3D` 在当前 Group 的 position 处居中显示 NSH 子控件，offset 为逻辑点偏移。interactive 默认 false，按钮需显式启用。distanceFactor 除以相机距离为缩放比，限制在 0.25 到 4 倍。Label3D 显示 text。每画布最多 256 个投影锚点，occlude 使用 CPU 拾取，按锚点判断，会增加每帧开销。Marker3D 是可拾取球体。
- DistanceMeasure 接收 start、end，每个局部单位按一米换算，可选 m、cm、mm。AngleMeasure 增加 vertex 顶点，返回小于等于 180° 的夹角。均测量输入坐标，外层缩放不会改变读数。测量线属于场景几何，计入对象且可遮挡射线。
