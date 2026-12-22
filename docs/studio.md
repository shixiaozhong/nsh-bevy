# 应用实验室

在 Windows 项目根目录执行 `.\dev.ps1 run`，选择“应用实验室”。各示例通过 nsh-bevy 公开导出接入。

## 模拟

[模拟示例](../examples/playground/src/Simulation.tsx) 初始暂停。点击“开始模拟”观察落球触地、回弹和休眠。“重置落球”恢复初始高度并暂停。开启粒子后，右侧发射器单独运行，暂停物理不会暂停发射。点击文字、球体或地台，或在调试器中选择对象，查看世界位置和线速度。用“聚焦对象”查看网格细节，用“恢复视角”回到全景。粒子没有可聚焦的网格边界。

从首页进入“灯光与动画”，点击“定位 1 秒”查看拆装中间姿态，点击“回到首帧”复位。参数和上限见[组件接口](api.md#物理粒子和立体文字)。

## 扩展

进入[扩展示例](../examples/playground/src/Extensions.tsx)，左侧球体与右侧屏幕共享同一场景。先切换“宽纹”和“细纹”，再旋转展台。选择“侧面拍摄”只改变屏幕内的视角。开启双色调可对整个主画面应用后处理。重建画布后可核对屏幕、材质和视角。点击球体和屏幕分别选中两个独立对象。

内置组件的参数见[扩展机制与自定义材质](api.md#扩展机制与自定义材质)。如需接入自己的 Rust 代码，参阅[原生插件接入](extensions.md)。

## 数字孪生与测量

[监控台](../examples/playground/src/Twin.tsx) 每秒模拟泵组状态。点击告警按钮或红点聚焦电机，选择测量显示底座长度和管口角度。

- 将 `createCameraController()` 传给 Canvas3D。第一帧后，`camera.project([x,y,z])` 将世界坐标转换为画布局部逻辑点和反向 Z 深度，视野外返回 null。`camera.unproject([x,y,depth])` 用相同深度还原世界坐标。保留最后一帧投影，解绑后返回 null。
- `Html3D` 在当前 Group 的 position 处居中显示 NSH 子控件，offset 为逻辑点偏移。interactive 默认 false，按钮需显式启用。distanceFactor 除以相机距离为缩放比，限制在 0.25 到 4 倍。Label3D 显示 text。每画布最多 256 个投影锚点，occlude 使用 CPU 拾取，按锚点判断，会增加每帧开销。Marker3D 是可拾取球体。
- DistanceMeasure 接收 start、end，每个局部单位按一米换算，可选 m、cm、mm。AngleMeasure 增加 vertex 顶点，返回小于等于 180° 的夹角。均测量输入坐标，外层缩放不会改变读数。测量线属于场景几何，计入对象且可遮挡射线。

## 变换编辑

“透视”和“正交”保留同一初始观察方向，“正面”切换至沿负 Z 轴观察的正交相机。移动模式可直接拖动零件，按开始时的视平面计算世界位移。此操作是自由移动，吸附用于轴手柄和微调。投影长度不足 8 个逻辑点的轴会临时隐藏，以免挡住零件中心。

[变换编辑](../examples/playground/src/Editor.tsx) 将同一个 TransformValue 绑定到物体和 TransformControls。value 含 position、rotation、scale 三元组，onChange 更新预览，onCommit 结束拖动，onDragging 可暂停环绕。translate 沿投影轴移动，rotate 沿手柄方向每逻辑点旋转一度，scale 每点增减 0.01。snap 是局部单位、弧度或缩放步长，0 关闭。缩放为正。手柄在目标的父坐标系内使用，避免与相机方向平行，重叠时可用 adjustTransform 做键盘微调。Bevy 自带 TransformGizmoPlugin 需要 PrimaryWindow 和光标抓取，这里复用 NSH 的 pan 与 Bevy 变换。

## 装配检查

在 ModelNode 上设置 `clip={{normal:[0,0,1],offset:0}}`，保留该节点局部坐标在单位法向上的投影不大于 offset 的一侧。子级默认继承。仅适用于可读的静态三角网格和浮点属性，单个图元最多三百万索引，不支持蒙皮、形变或动态骨骼剖面。切口不封盖。调整剖面会在 CPU 重新裁剪，不建议逐帧更新。移除 clip 自动还原共享网格。Bevy 的相机近裁面影响整个视野，这里按实例裁剪并插值属性，渲染、拾取和取景共用结果。

[装配检查](../examples/playground/src/Inspect.tsx) 使用零件名配置拆解位移，隔离和透视分别用 visible 与半透明材质覆盖。不同装配的层级及拆解方向需按实际模型配置。透视模式仍会拾取前方半透明零件。

## 画质

Camera3D.effects 使用 Bevy 的 HDR、Bloom、SSAO 和 FXAA。antiAlias 可选 msaa4（默认）、fxaa 或 off。toneMapping 为 none（默认）、reinhard 或 aces。bloom 为 0 到 1 的泛光强度，默认 0。ssao 默认关闭，启用时需要 fxaa 或 off 和至少 5 个着色阶段存储纹理槽位。视野外的物体不参与屏幕空间遮蔽。画质设置会增加中间纹理与 GPU 开销。未声明时维持原有默认输出。见[画质示例](../examples/playground/src/Quality.tsx)。

## 场景调度

[场景调度](../examples/playground/src/Detail.tsx) 中的 LOD 接收局部 position、包围球 radius、切换距离 distance、最远距离 maxDistance 和 near、far 两个子树工厂。Bevy 的 Frustum 和 VisibilityRange 在相机更新后决定下一轮挂载。远近阈值按世界单位计算，区间左闭右开。视锥外卸载整个分支，返回后 AssetServer 异步重载，切换时可能短暂留空。半径需覆盖整个分支。LOD 与空间标注共享 256 个锚点名额。普通网格继续使用引擎的视锥剔除。

每个 Canvas3D 可声明一个 SceneBudget。instances 限制批量成员，vertices 限制自定义网格顶点，models 限制 glTF 实例数，textures 限制独立贴图用途组合，不统计 glTF 内嵌图像。超限通过 onFault 拒绝新场景，修正后重试。仅收紧现有上限，不代表显存字节配额。

## 存档

[存档](../examples/playground/src/Archive.tsx) 通过 createSceneHistory 管理场景。点击对象选择，移动后可撤销和重做。导出 JSON 到文本框，可复制、修改并导入。示例通过 NSH Storage 的单一应用键持久化，保存会覆盖同名示例存档。

SceneDocument 含初始 camera 和最多 512 个 objects。支持 box、sphere（color）和 model（宿主 assets 下的 src），每项包含唯一 id、position、rotation、正数 scale。SceneObjects 负责创建相机和物体。importScene / exportScene 校验 JSON 字段、范围与路径，长度上限 512000 字符。模型资源需另行提供。history.commit 用完整文档记录一步，默认最多 50 步。撤销后编辑清空重做分支，非法导入不改历史。current() 按只读快照使用。

Bevy DynamicWorld 面向 ECS 组件。这里保存可由不同宿主重新创建的声明子集，不包括回调、环绕偏移、GPU 资源、动画进度、嵌套分组或任意 TSX。
