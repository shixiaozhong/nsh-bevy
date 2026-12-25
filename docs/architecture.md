# 渲染和场景同步

新增或改造底层功能前，请遵循 [AGENTS.md 中的 Bevy 复用与选型规则](../AGENTS.md)。

## 场景运行时

每个 Canvas3D 在 TSX 上下文中维护独立的对象句柄和帧订阅。运行时写入合并到节点的 local 字段，复用已有的增量序号、确认和快照恢复机制。对象句柄随挂载释放，业务 ID 重用时不继承上一对象的运行时状态。NSH 的 requestAnimationFrame 驱动自定义回调，batch 合并同一轮的变换更新。

原生补间使用 Bevy 的 bevy_curve 特性、EaseFunction 和 Animatable 对 Transform 的插值实现。Tween 挂在逻辑节点根实体上，在 Update 阶段更新，随后由 Bevy 传播全局变换。相同目标重发不会重置起点。按需渲染在补间期间保持唤醒，到达终点后移除组件。快照只保存目标，JS 不需要逐帧往返读取实体。

## 对外接口

从 `nsh-bevy` 导入。每个逻辑节点需要位于 `Canvas3D` 内部。场景采用右手坐标系，Y 轴向上，默认相机和灯光朝向原点。相机和光源使用世界坐标，不随 Group 变换。

| 组件 | 属性 |
| --- | --- |
| Canvas3D | `class` 默认为 flex-1。speed 为全场景绕 Y 轴旋转的弧度每秒，限制在 -10 到 10，默认为 0。改变 reset 的值可归零角度并恢复相机。 |
| Camera3D | position 三元组，默认相机位于 [4.7, 3.7, 7]。不可与 Y 轴共线。 |
| DirectionalLight | position 三元组，illuminance 单位 lux，范围 0 到 100000。未声明时使用 3100 lux 的默认光源。 |
| Box | 可选 color、material，position 默认原点，size 为三个方向的边长，默认 [1, 1, 1]。 |
| Sphere | 可选 color、material，position 默认原点，radius 默认为 0.5。 |
| Mesh、Line | 自定义三角网格与可拾取折线。参数见[几何体与贴图](api.md#自定义几何体与贴图)。 |
| EnvironmentMap | 画布内唯一的全景光照，brightness 大于零时显示背景。 |
| StandardMaterial | Box、Sphere、Mesh、Instances 或 ModelNode 的材质。color 默认继承几何体颜色或白色，emissive 默认黑色，指定 emissiveMap 时默认白色。metalness、roughness、opacity 范围均为 0 到 1，分别默认 0、0.55、1。 |
| Group | 变换容器，按嵌套顺序相乘，上限 32 层。 |
| OrbitControls | 每个画布一份，enabled 默认 true，target 默认为原点，minDistance 与 maxDistance 默认 0.25 和 200，有效范围 0.01 到 10000。 |
| GLTFModel | src 是相对应用 assets 目录的本地路径，scene 是可选的零基索引。默认使用文件指定场景或首个场景。支持 onLoad 和 onError。 |
| ModelNode | 在 GLTFModel 内按 name 覆盖原节点的 visible、highlighted、position、rotation、scale 和 material。 |

Group、Box、Sphere、Mesh、Line、Instances、GLTFModel 的 position 默认为原点，rotation 为 XYZ 欧拉弧度，scale 可传数值或 XYZ 三元组，每轴绝对值范围 0.001 到 1000。每个局部变换先缩放、再旋转、最后平移，沿 Bevy ChildOf 关系逐层合成。模型和组挂载时分配稳定 ID，父组必须先于子节点注册。相机和方向光独立于场景旋转根节点。

颜色使用 `#RRGGBB`。材质按 UNORM 预览调色，不保证精确的 sRGB 还原。最多一台相机、一盏平行光和 1024 个空间节点（含组和模型实例）。方向向量长度须在 0.1 到 1000 之间，几何尺寸（含球直径）须在 0.001 到 1000 之间。

`onRendered({ width, height, backend, count })` 表示 Bevy 已处理新场景或尺寸，不能用作 GPU 完成栅栏。无效数据由 `onFault(message)` 返回，保留上次有效场景。修复数据后可以继续渲染。初始化或渲染器失败时，可在设备仍可用的条件下递增 recover 重建画布。

## 第六阶段 · 批量实例与更新成本

`Instances` 可放在 Group 内，支持相同的变换、颜色、材质与对象回调。positions 以局部空间三元组数组声明，可为空，整个画布最多 50000 个批量实例。shape 取 box（默认）或 sphere，size 默认 [1,1,1]，球体按三轴直径缩放。位置或材质改变时传入新的响应式值。批量对象按数组下标复用实体，重新排序会改变下标对应的业务对象。

一个批次使用一个 TSX 逻辑节点、一个父实体、一份基础材质和共享网格。每个位置对应一个可拾取的 Bevy 子实体，网格与材质相同的成员可由 Bevy 自动合批。每批一次绘制并无保证。改变共同变换只修改父级，改变基础颜色复用材质句柄，成员增减保留相同前缀。静止画布不重复写入相同的旋转变换。将位置数组保存在信号或模块常量中。坐标变化请替换数组，避免原地修改。仅改变材质或共同变换时，已确认的同一坐标数组无需重传。

点击或移动回调的 instanceIndex 是命中成员下标，enter / leave 沿批次边界触发。相机按 id 聚焦整个批次。FrameInfo.count 包括单独几何体、glTF 实例和所有批量成员。instanceCount 只计批量成员，batchCount 为 Instances 节点数，两者都不是 GPU 绘制次数。普通几何体和 glTF 使用原有 API。

## 第五阶段 · 动画、灯光和辅助几何

`ModelInfo.animations` 按文件顺序列出片段名。未命名片段使用 Animation 加索引，重名时可直接用零基索引。将 `animation={{ clip, playing, loop, speed, restart }}` 传给 GLTFModel。只有 clip 必填。playing、loop 默认 true，speed 默认 1，允许 0.01 到 16。改变非负整数 restart 从头播放。暂停保留当前时间，删除 animation 恢复基础姿态。每个实例绑定自己的 Bevy AnimationPlayer，播放时请求连续帧，暂停或单次结束后可停帧。动画轨道控制的变换通道不宜同时由 ModelNode 改写。当前验证样本覆盖刚体位移，未验证蒙皮或形变动画的拾取。

| 组件 | 参数与单位 |
| --- | --- |
| AmbientLight | 全局环境光，仅一份。brightness 默认 80，范围 0 至 100000。 |
| DirectionalLight | position 指向原点，illuminance 为 lux。支持 color、shadows。 |
| PointLight | position 采用世界坐标。intensity 默认 15000 流明，range 默认 20。 |
| SpotLight | 同 PointLight，另有 target 默认原点，angle 为外半角弧度，默认 0.6，范围 0.01 至 1.56。 |
| Ground | 水平接影面，size 默认 10，y 默认 0。 |
| Grid | 水平网格，size 默认 10，divisions 默认 20，范围 1 到 256。y 默认 0.005，避免与地面重叠。 |
| Axes | position 默认原点，size 默认 1，红绿蓝对应 XYZ 正向。 |

颜色使用 #RRGGBB。各光源默认白色，阴影默认关闭。点光源和聚光灯合计最多 16 盏，阴影贴图预算为 12 个面，点光源占 6 面，聚光灯占 1 面。灯光与辅助组件使用世界坐标，不参与拾取、取景和对象数统计。网格和坐标轴各使用一份线段网格。

## 第四阶段 · 模型实例与相机

- `GLTFModel.onLoad(info)` 在实例就绪后触发。ModelInfo 含业务 id、src、请求的 scene 以及 nodes、animations 数组。每个 ModelNodeInfo 给出 name、parent（顶层为 null）、meshCount（直接挂载的网格图元数）和原始局部 position、rotation、scale。场景包装实体和内部图元不作为节点列出。此时可发相机命令，画面完成调度的通知仍用 onRendered。
- 同一实例改变外部变换或节点控制项不重复触发 onLoad。换文件、切换场景或重新挂载会重新加载。文件读取、依赖或场景索引错误触发 `onError(message)`，并通过画布 onFault 汇总。路径格式、重复控制项和无效材质属于场景校验错误，查 onFault。
- `ModelNode` 的 name 必须匹配文件节点，大小写敏感。相同名称匹配全部同名节点，同一实例只声明一份同名控制项。建议导出时让节点名称唯一。不存在的名称由 onFault 报告。选择事件仍由 GLTFModel 接收，使用 event.nodeName 定位。
- 各变换属性独立覆盖原局部值，旋转为 XYZ 弧度。隐藏父级后整棵子树不可见且不可拾取。材质与琥珀色高亮沿层级继承，子级可用 highlighted={false} 关闭继承的高亮。材质使用 material 属性或 StandardMaterial 子组件。移除覆盖后恢复导入值和原始材质句柄，不会修改另一个实例共享的材质。
- 每个画布创建一个稳定的 `createCameraController()`，传给 `Canvas3D.camera`，挂载后调用。用 `focus(id)` 聚焦 Group、Box、Sphere 或 GLTFModel，用 `focus(id, nodeName)` 聚焦模型零件及后代。`fit()` 取景全部可见网格，`reset()` 仅重置相机。Canvas3D 的 reset 计数还会归零场景旋转。
- 取景按命令执行一次，采用初始观察方向，基于当前世界变换、可见网格包围盒、投影视角和宽高比计算距离。之后 OrbitControls 围绕新中心操作。缩放范围仍受 minDistance 和 maxDistance 限制。尺寸或模型位置改变后可再次 fit。取景不处理其他零件遮挡，目标不存在或全部隐藏时触发 onFault。

## 拾取与事件

视口查询使用 Bevy Camera.viewport_to_world，正交投影由 OrthographicProjection 和 FixedVertical 控制。相机过渡复用已有 Tween，切换投影时直接替换 Projection。正交模式下遮挡判断沿相机前向比较深度。取景时根据可见包围盒和视口比例计算正交高度。

公共射线和手势查询共用带序号的请求数组，NSH 合并属性时保留未确认的请求。原生端在世界变换更新后按批返回结果。最近命中沿用距离裁剪，查询全部命中时保留各网格最近的交点再排序。世界三角形和 UV 取自 bevy_picking。NSH 提供窗口输入和逻辑坐标，TSX 维护组件冒泡、按下时的投影快照与捕获对象。NSH 在超过按压阈值时可能提前结束 press，捕获持续到鼠标真正释放。

- 在 Box、Sphere、GLTFModel 或 Group 设置字符串 `id`。省略时回调使用内部编号的字符串，仅在本次挂载期间有效。内部编号独立于业务 ID，节点卸载后丢弃迟到的命中。
- `onClick`、`onPointerMove` 从叶节点沿 Group 向上传递。`onPointerEnter`、`onPointerLeave` 仅通知新进入或刚离开的那段路径。同组内切换零件不会重复触发组的移入移出。`stopPropagation()` 仅作用于当前事件。点击背景时调用 Canvas3D 的 `onPointerMissed()`，不会穿过没有回调的实体。
- 事件中的 `id` 指命中对象，`currentTargetId` 指当前处理者，`position` 是世界坐标三元组，`distance` 是到相机的世界距离。glTF 中的网格归属对应的 GLTFModel 实例，`nodeName` 取最近的具名父节点，可能为空或重复。离开事件沿用最后一次命中。
- Bevy 0.20 的求交算法使用固定的行列式容差。网格新增或修改时，通过 `AssetEvent<Mesh>` 记录正面也可能被忽略的微小三角形。拾取时将这些面转换到局部单位尺度再调用同一求交接口，与常规命中比较世界距离。移除网格时一并清除记录。
- NSH 发送画布局部逻辑坐标，按帧缩放和相机视口换算。Bevy 更新世界变换后发射射线。用 Bevy 的 `RayCast3d` 筛选世界包围盒，和相机取景共用包围盒计算，避免对每个未命中的对象求逆矩阵。通过 `bevy_picking` 的 `ray_mesh_intersection` 做双面求交，按世界距离选最近命中，不注册额外的窗口指针系统。三角带按三个起始偏移分为三组列表，无需复制索引。只检查 CPU 可读的静态三角形，不采样纹理透明区域或 GPU 顶点变形。
- 点击和悬停分开传递，同类输入在帧内合并。悬停随鼠标移动更新，静止指针下的场景动画不会持续重算。按下后移动超过 4 个逻辑单位抑制点击。相机操作仍由 OrbitControls 控制。

## 材质

支持材质的组件使用一个 StandardMaterial 子组件或一个 `material` 属性，材质内的 color 优先。单独使用几何体的 color 时沿用第二阶段的自发光调色。alphaCutoff 优先使用 AlphaMode::Mask，否则 opacity 小于 1 时使用 AlphaMode::Blend，半透明表面可拾取，完全透明的材质不挡住后方对象。glTF 使用文件内材质。复杂相交透明表面的排序受 Bevy 混合管线限制。

## 分工

1. TSX 组件通过 NSH Context 注册惰性读取函数，卸载时注销。每个模型在挂载期间拥有稳定的数字 ID。按依赖缓存每个节点的读取结果。首帧使用完整节点列表，后续使用已确认的基线发送增量。速度和重置计数单独绑定。
2. Rust 合并补丁，在修改 ECS 之前验证整个候选场景。Graph 按 ID 对比，复用实体、网格和材质句柄，更新变化的属性并销毁消失的节点。方块和球体共用两份单位网格，模型大小由 Transform 控制。
3. `GpuRenderer::prepare` 优先直接使用 NSH 0.11.0 提供的 `Device`、`Queue`、`Adapter` 与 `Instance`，并按当前设备缓存供重建时复用。仅在宿主或离线测试未提供 `Adapter`/`Instance` 时，回退到独立枚举 `Instance` 匹配适配器（Windows DX12 通过 D3D12 LUID 与 DXGI 描述匹配；HAL unsafe 代码块只查询标识，借用不超出保护对象的生命周期）。
4. 手动初始化 Bevy，禁用独立窗口和流水线渲染。保留 SubApps，由 NSH 的渲染线程驱动。NSH 等待当帧提交完成，因此在初始化 Bevy 全局任务池时将帧内计算池限制为一个工作线程，以减少调度开销。I/O 和异步计算池沿用默认配置。每帧重新绑定 NSH 提供的真实 TextureView 和格式，再调用 update。整个过程无需从 JS 逐帧同步矩阵，也不由扩展读回像素。NSH 的平台合成仍可能回退到读回路径。
5. 旋转使用 NSH 帧时间，单帧增量上限 100 毫秒。静止画布在初始化时最多连续绘制 4 帧，给相机、网格和 PBR 管线准备时间。后续场景变化或尺寸改变时补绘 1 帧。补帧期间收到的变化会合并到当前批次，批次结束时发出 rendered 事件。当对象计数下降时额外保留至少 5 帧处理资产回收。按需模式下速度为 0、没有播放、加载或采样任务且补帧结束后停止连续请求帧。这个帧数是针对当前版本验证的经验值，升级 Bevy 后应重新检查静止首帧截图。

## 视角与异步资源

- 鼠标拖动和滚轮通过独立的 orbit 属性发送视角增量，Rust 根据初始相机与目标的距离计算观察变换。俯仰角限制在 ±1.56 弧度。相机操作不重建场景或重复发送节点列表。
- 模型的 src 和 scene 不变时复用 glTF 句柄和实例，更新外层变换即可。Bevy 使用工作目录下的 assets，禁用文件内相机、灯光，依赖加载完成后挂载 WorldAssetRoot。加载期间保持帧调度，直到 WorldInstance 就绪并补绘完毕，再通知 onRendered。count 统计 Box、Sphere 和 GLTFModel 各一个，并加上批量成员数，组与 glTF 内部网格不计入。
- 仅加载受信任的本地或随应用打包的 `asset:/` 资源，文件名使用 / 分隔。路径检查拒绝绝对路径、父目录和片段标识。桌面端默认从工作目录 `assets/` 读取，Web 端通过 Bevy `HttpWasmAssetReader` 从 `/assets/` 拉取（建议用 NSH `?url` 静态导入以确保随应用提供）。异步文件错误发生在新场景应用之后，已切换的节点不会回滚。可切换为有效 src 或卸载失败节点来恢复。

## 兼容性

项目使用 NSH 0.11.0、Bevy 0.20.1 和共享的 wgpu 30。不要单独升级到依赖 wgpu 31 的 Bevy 开发分支。升级后分别检查原生 crate 和 NSH 生成的宿主依赖树。

NSH 0.11.0 已通过 `GpuContext::adapter()` 与 `GpuContext::instance()` 提供原始 Adapter 与 Instance（见 [longbridge/nsh#7162](https://github.com/longbridge/nsh/issues/7162)），`renderer.rs` 已优先直接使用它们，仅在未提供来源时回退到枚举匹配。当前版本的共享设备回调约束见下文。

## 第八阶段 · 增量更新、拾取与资源释放

- 每个画布单独维护序号和挂载键。TSX 发送新增或变更的节点与移除的键。原生端应用后确认序号。若上次未收到确认（例如宿主合并了连续变更），下一次发送完整快照。基线过期、重复键、越界坐标与非法父子关系均在修改 ECS 前拒绝，保留有效场景。
- Instances 复用同一批次已确认的坐标数组。Rust 用共享只读切片保留坐标，避免普通材质修改时重新检查每个位置。仍会遍历逻辑节点校验结构。替换坐标发送该批全部位置，保留相同下标的实体，只改动变化的变换。
- 每批使用局部空间包围盒层次结构（BVH）。交互画布对至少 1000 个成员的批次通过 Bevy 的 `AsyncComputeTaskPool` 预建索引，每批最多保留一个任务。排队时只持有弱引用，替换或卸载批次时释放任务。小批次按需构建，首次点击若早于建树完成仍可能等待。整体变换或改色保留索引。用 `RayCast3d` 在批次空间筛选候选，最终命中仍与普通对象和 glTF 一起按世界距离比较。
- 卸载普通几何体或批次时释放私有材质，批次子实体随根节点移除。共享单位网格保留到画布销毁。glTF 及依赖由 Bevy 根据句柄生命周期回收，多个实例共享的资源不会被提前删除。计数反映主世界资产，不涵盖驱动缓存。GPU 计时使用异步读回，最多保留一份在途样本。

## 第九阶段 · 设备共享与恢复边界

同一窗口的两个 gpuView 共享 NSH 提供的设备和队列。每个画布独立持有 SubApps、Graph、场景快照、控制器、拾取索引和计时器。各自的 ManualTextureViews 属于不同的世界，手动渲染目标编号可以相同。每帧都使用宿主最新提供的 TextureView。

Bevy 的 RenderPlugin 在 finish 中安装设备级回调，后初始化的画布会替换此前的回调。库在每次初始化后重新安装面向该设备的统一回调。同步错误通过线程上的提交范围定位到当前画布。无法可靠归属的异步错误只记录日志。设备丢失通过弱引用通知所有仍挂载的画布并唤醒它们。每次故障只报告一次，避免重复调度。

wgpu 的设备编号可能在不同 Instance 中重复。这里在 HAL 守卫有效期内比较 DX12 设备对象的身份，避免把替换设备误判成旧设备。发现设备更换时释放旧的世界和计时资源，重新初始化渲染器并重放已验证的场景快照。坐标数组保留在 CPU 侧，不需再经 TSX 传输。

NSH 0.11.0 管理设备和窗口呈现。wgpu 的回调设置会覆盖原处理器，当前 API 没有读取并串联宿主先前回调的能力。其他库后续设置同类回调也可能改变通知行为。若宿主在丢失设备后停止提供帧，组件无法保证送达回调，也不能自行替换宿主设备。离屏测试覆盖逻辑设备销毁及宿主交付新设备，不覆盖系统级显卡重置。

## 第十阶段 · 几何体与资源同步

- `geometry.rs` 将自定义三角形和折线路径转换为带索引的三角网格。Line 沿局部路径平行移动八边形截面，开放端封口。它有实际厚度，受透视和非均匀缩放影响。急弯和过粗的线可能自交。
- TSX 对已确认的几何数组按引用比较。材质和变换更新可以省略几何数据，原生端复用快照中的只读缓冲。改变顶点时替换已有网格资产的内容，清除旧包围盒。卸载时删除独占网格和材质。拾取和取景都使用对应实体。positionsSent 统计传输的顶点位置或路径点，排除索引、法线、UV 和展开生成的顶点。
- `texture.rs` 通过 `AssetServer::add_async` 在 Bevy 的 I/O 任务池中加载贴图，由 Bevy 管理加载状态和资源释放。按路径和用途缓存句柄，区分同一文件的颜色图、线性数据和全景图。保留自定义解码入口以检查规范化路径位于宿主 assets 内，并限制尺寸和解码分配。画布只保留当前声明所需的句柄，旧场景的材质或相机仍可持有原图。暂不监视文件变更。
- 全景按经纬方向双线性采样为六面 RGBA16F 立方图，每面边长取全景宽度四分之一向上取整到二的幂，再限制到 64 至 512。PNG 和 JPEG 先转线性颜色，HDR 保留高动态范围。Bevy 通过 GeneratedEnvironmentMapLight 生成漫反射和镜面预过滤贴图。Skybox 和光照共用旋转方向，亮度可单独设置。
- 场景声明校验通过后，等待材质和环境正在使用的贴图就绪才应用 ECS 变更并确认序号。失败通过 onFault 报告，旧场景继续显示。修正输入后重新提交。重建画布时根据声明重新加载贴图，旧世界句柄不跨设备使用。glTF 自带资源仍走独立的模型加载流程。

## 第十五阶段 · 组件生态

- [simulation.rs](../src/simulation.rs) 将物理和粒子声明注册到原生组件表。首次渲染前从场景决定是否启用模拟。Bevy 在 App::finish 后关闭插件注册，因此首次向已运行的普通画布加入模拟组件时通过现有恢复流程重建，后续移除或添加组件无需再次重建。
- `physics`（`bevy_rapier3d`）、`particles`（`bevy_sprinkles`）与 `text3d`（`meshtext` + `bevy/bevy_text` + `bevy/default_font`）作为可选 Cargo features 暴露，默认全部开启以保持完整能力。不需要对应能力的宿主或构建可关闭默认特性按需启用，未启用的组件会在场景校验阶段返回明确错误提示，不影响 `onInspect` 调试或其他渲染功能。
- Bevy 0.20.1 的核心模块不含完整刚体求解器或粒子发射器。Rapier 0.37 在 PostUpdate 同步刚体、碰撞体和速度，模拟步长最多 1/30 秒，每步两个子步。写回的姿态与最近一次声明分开保存。Sprinkles 0.4 使用 Bevy 的粒子资源、计算管线和实例绘制，单次发射结束由 Finished 通知。首次发射会把默认的颜色渐变烘焙为一张图像，GradientTextureCache 在同一画布中复用该图像，移除发射器后保留缓存。Hanabi 0.20 在本机 DX12 的 zero_buffer 管线上触发 DXC 编译错误，未纳入依赖。
- [animation.rs](../src/animation.rs) 为每个模型实例建立包含全部片段的 AnimationGraph，用 AnimationTransitions 管理混合权重，用 ActiveAnimation 定位。保持原有节点覆盖与设备重播流程。
- [geometry.rs](../src/geometry.rs) 使用 Bevy 内置字体数据。Text2d 不提供字形挤出的实体几何，因此由 meshtext 生成三角形，再复用 Bevy Mesh 的法线、包围盒以及现有材质、拾取和顶点预算。
- 调试器只查询挂有 Target 的场景实体，通过 NSH 事件发送世界变换、可见性和刚体状态。面板由宿主绘制，不需要额外窗口、渲染设备或输入层。

## 第十四阶段 · 插件、材质与副相机

- [extensions.rs](../src/extensions.rs) 保存进程内的插件构造函数，在每个 App 完成初始化前安装。组件、材质和后处理的名称表属于单个 World。场景补丁保留名称与 JSON 参数，绑定时完成参数解码和校验。设备重建时按声明创建新资源。
- 原生组件附着在 Group 的根实体，保留 ChildOf、变换和对象 ID。材质附着在普通几何体的网格实体，保留原始标准材质句柄，切回普通材质时恢复。相同类型的自定义材质修改参数时原位更新资源。后处理组件只附着到主相机。各扩展的构造方式及约束见[插件接入](extensions.md)。
- [shaders.rs](../src/shaders.rs) 使用 Bevy 0.20.1 的 MaterialPlugin 和 FullscreenMaterialPlugin。示例 WGSL 由原生插件嵌入，管线、材质绑定、全屏三角形和视图中间纹理由 Bevy 管理。项目只负责注册、参数转换和挂载关系。
- RenderTexture 使用 Image::new_target_texture、RenderTarget::Image 和顺序为 −1 的 Camera3d。主相机可见图层 0 和 1，副相机只看图层 0，接收实时纹理的表面使用图层 1。自定义插件应为其他用途选用第 2 层及以上。保持尺寸时移动副相机复用相机实体和目标图像，改变尺寸时替换目标。移除表面时清理副相机并释放句柄，图像和材质由 Bevy 回收。

## 第十三阶段 · 资源预加载和实例更新

- `preload.rs` 在画布内持有 Bevy 强句柄。模型与 `GLTFModel` 使用相同的加载设置和递归依赖检查。纹理按路径和用途从现有缓存取得句柄。预加载只维持帧调度，不创建模型层级，也不延迟射线、投影或场景确认。每个声明在当前句柄完成或失败时通知一次，卸载时解除 TSX 监听，设备恢复后按声明重新绑定。
- `Instances.geometry` 使用与 `Mesh` 相同的网格构造和顶点预算。每批持有一个网格句柄。相同成员颜色在批内共用材质句柄，最后一个使用者移除或改色时释放。材质其他属性仍由整批统一控制。
- 坐标、网格和基础属性按数组引用分别比较，原生快照通过 `Arc` 复用只读数据。只有覆盖列表变化时，比较前后列表的下标并集，按需更新相应实体。删除覆盖时从基础数组恢复。宿主合并变更导致确认序号落后时，完整快照也能独立还原当前覆盖。
- 网格通过 Bevy 的 `MeshAabb` 取得局部边界，考虑偏心、轴向最大缩放和旋转，按保守范围建立共享 BVH。覆盖了变换的成员跳过旧位置筛选，单独加入候选，最终仍对实际网格和变换求交。少量移动可保留原索引。每次拾取还要检查覆盖列表，大量变换宜更新基础数组。颜色不改变空间边界。
