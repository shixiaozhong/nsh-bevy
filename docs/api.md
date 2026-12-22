# nsh-bevy 本地公开接口

Windows 桌面应用从 `nsh-bevy` 导入 TSX 组件，场景组件放在各自的 Canvas3D 中使用。组件使用同名 Props 类型或直接声明的参数类型。保留组件实例，使用 NSH signal 驱动属性。

| 用途 | 组件 | 相关类型 |
| --- | --- | --- |
| 画布与取景 | Canvas3D、Camera3D、OrbitControls | FrameInfo、CameraController、Vec3、RendererState、Benchmark、PerformanceStats、Raycaster、RayInput、RayHit |
| 层级、交互 | Group | ObjectProps、TransformProps、PointerEvent3D |
| 场景运行时 | createObjectRef、useScene、useFrame | ObjectRef、ObjectHandle、SceneRuntime、FrameState、Transition |
| 几何体与材质 | Box、Sphere、Mesh、Line、StandardMaterial、Instances | SolidProps、MeshProps、MeshData、LineProps、Vec2、InstancesProps、InstanceUpdate、StandardMaterialProps |
| 资源预加载 | useGLTF、useTexture | AssetResource |
| 原生扩展 | NativeComponent、ShaderMaterial、PostProcess、RenderTexture | NativeComponentProps、ShaderMaterialProps、PostProcessProps、RenderTextureProps |
| 模拟和立体文字 | Physics、RigidBody、ParticleEmitter、Text3D | PhysicsProps、RigidBodyProps、ParticleEmitterProps、Text3DProps、SceneObjectInfo |
| glTF | GLTFModel、ModelNode | ModelInfo、ModelNodeInfo、AnimationProps |
| 灯光与阴影 | AmbientLight、DirectionalLight、PointLight、SpotLight、EnvironmentMap | 位置用 Vec3，颜色用 #RRGGBB |
| 场景参考 | Ground、Grid、Axes | 世界坐标，Y 向上 |
| 空间标注、测量 | Html3D、Label3D、Marker3D、DistanceMeasure、AngleMeasure | Html3DProps、Label3DProps、Marker3DProps、DistanceMeasureProps、AngleMeasureProps |
| 编辑、剖切、画质 | TransformControls、ModelNode、Camera3D | TransformValue、TransformMode、ClippingPlane、CameraEffects |
| 调度、存档 | LOD、SceneBudget、SceneObjects | LODProps、SceneBudgetProps、SceneDocument、SceneObject |

[应用实验室指南](studio.md) 包含相机 project / unproject、adjustTransform、importScene、exportScene、createSceneHistory 和以上组件的调用方式与限制。

## 接入约定

1. 挂载前用 `createCameraController()` 创建控制器并传给 Canvas3D.camera。每个画布固定使用一个控制器。挂载后可调用 `fit()`、`focus(id, nodeName?)` 和 `reset()`。
2. 按需声明 OrbitControls。点击最近可见物体时，事件向 Group 传递。业务 id 应唯一，批量对象另看 instanceIndex，模型零件另看 nodeName。点击空白由 Canvas3D.onPointerMissed 处理。
3. GLTFModel 的 src 相对宿主 assets。onLoad 返回节点层级与动画名，按文件内名称控制 ModelNode。模型材质覆盖仅作用于当前实例。未配置 animation 时保持静止。设置 playing 为 false 暂停，restart 递增重播，loop 为 false 时只播放一次。
4. onRendered 的 width、height 是物理像素。count 为场景对象数，含批量成员。batchCount、instanceCount 仅统计 Instances。该事件用于场景和尺寸确认，不能据此测量每秒帧数。onFault 返回场景或设备错误，onError 用于模型加载错误。
5. 框架数据结构、内部数字 ID、Rust 注册模块和 gpuView 属性不是调用方接口。只传递公开属性。运行期范围和默认值见[场景同步说明](architecture.md)。

## 场景运行时

`useScene()` 和 `useFrame(callback)` 在 Canvas3D 的子组件初始化时调用。每个画布有独立的对象和订阅。以下示例用两个组分别控制整体移动和叶片旋转。

```tsx
import { Box, Canvas3D, Group, createObjectRef, useFrame, useScene } from "nsh-bevy";

function Fan() {
  const rotor = createObjectRef();
  const scene = useScene();
  useFrame(({ delta }) => rotor.current?.rotateY(2 * delta));
  return (
    <Group id="fan" onClick={() => {
      scene.getObject("fan")?.animateTo({ position: [0, 1, 0] }, { durationMs: 650 });
    }}>
      <Group objectRef={rotor}>
        <Box size={[2, 0.12, 0.25]} />
        <Box size={[0.25, 0.12, 2]} />
      </Group>
    </Group>
  );
}

export function Scene() {
  return <Canvas3D><Fan /></Canvas3D>;
}
```

### 对象与批量更新

- 每次挂载只创建一次 `createObjectRef()`，通过 `objectRef` 绑定。NSH 为原生视图保留了 `ref`。支持 Group、Box、Sphere、Mesh、Line、GLTFModel、Instances 和 Marker3D。模型和批量实例的引用指向整组的根节点。
- `ref.current` 在挂载前和卸载后为 `null`。同一引用不能同时绑定多个节点。卸载后再操作缓存的旧句柄会抛错，重新挂载应重新读取 `current`。
- `scene.getObject(id)` 查询当前画布中第一个匹配的对象，未找到时返回 `undefined`。建议使用唯一的业务 ID。查询和引用都反映 TSX 挂载状态，不能用来判断模型是否已经加载。
- `getTransform()` 返回局部目标值，包含 position、rotation、scale 三个三元组。它不读取 GPU 或补间中间姿态。`setTransform(patch)` 只覆盖传入字段，`rotateY(radians)` 累加局部 XYZ 欧拉角的 Y 分量。`reset()` 清除全部覆盖，恢复当前声明属性。
- `scene.batch(() => { ... })` 使用 NSH 的同步批处理，同一批内可以读取前一次写入的目标。每次帧回调所在的整轮调度已经批处理。请用新数组提交变换，不要就地修改返回值。

### 帧订阅与原生补间

- `useFrame(({ delta, elapsed, scene }) => { ... })` 返回停止函数，组件卸载时自动停止。每个画布共享一个 NSH 显示帧时钟，时间单位为秒。首帧 delta 为 0，最后一个订阅停止后时钟重置。订阅期间会持续请求 NSH 动画帧，按需渲染的画布在场景更新时才需要重绘。回调不代表 GPU 提交或完成。
- `animateTo(patch, { durationMs, easing })` 接受 1 至 60000 的整数毫秒，默认 `cubicInOut`，也可选 `linear`。Bevy 在渲染端插值局部变换，旋转通过四元数插值。连续整圈旋转可使用 `rotateY`。
- 每个对象同一时间有一个变换目标。中途改动画目标会从当前显示姿态重新开始。直接写入或复位会停止该对象的补间。要独立执行多种运动，可像示例一样嵌套 Group。缩放跨正负号、重新挂载和画布重建时直接应用目标，避免经过零缩放或重放过期动画。

## 相机、指针与射线查询

在组件初始化时创建一次 `const camera = createCameraController()`，绑定给 `Canvas3D`。相机、轨道控制和渲染目标属于各自的画布。

```tsx
<Canvas3D camera={camera}>
  <Camera3D position={[0, 0, 6]} projection="orthographic" height={5}
    near={0.1} far={200} transition={{ durationMs: 420 }} />
  <OrbitControls />
  <Box id="housing" onDoubleClick={e => camera.focus(e.id)} />
</Canvas3D>
```

| Camera3D 属性 | 约定 |
| --- | --- |
| projection | 默认 perspective。orthographic 使用固定垂直跨度，横向范围随视口宽高比变化 |
| fov | 透视相机的垂直视场角，弧度，默认 π/4，范围 [0.001, π) |
| height | 正交相机初始视野高度，世界单位，默认 6，范围 0.001 至 100000 |
| near、far | 透视默认 0.1 和 1000，正交默认 0 和 1000。near 非负且小于 far，透视 near 必须大于 0。透视远距沿用 Bevy 的视锥剔除规则 |
| transition | 初始位姿直接生效。此后修改位置或执行取景时可用和 animateTo 相同的时间与缓动参数。投影参数即时更新，轨道拖动直接控制相机 |

### 查询命中

`useScene()` 和相机控制器提供相同的异步查询。在场景就绪后调用。画布查询使用左上角为原点的逻辑坐标，位置可通过 `camera.project(point)` 获取。世界射线的方向无需归一化，但不能为零。

```ts
const first = await camera.raycast([120, 80]);
const hits = await camera.raycastAll({ origin: [0, 0, 8], direction: [0, 0, -1] });
```

- `raycast` 返回最近的 `RayHit` 或 `null`，`raycastAll` 沿射线从近到远返回每个命中网格的最近交点，未命中返回空数组。同一 glTF 实例内多个图元可能共享业务 ID。世界射线可查询视口外的对象。
- 命中包含 `id`、世界坐标 `position`、世界空间三角面法线 `normal`、`distance`，以及可用时的 `uv`、`nodeName`、`instanceIndex`。画布查询距离从相机位置起算，世界射线从 origin 起算。没有 UV 或经过微小三角形兼容路径时 UV 可缺省。仍按静态 CPU 网格拾取。
- 同一画布最多同时等待 128 个查询，包含内部手势查询。超限、无效输入、画布卸载或渲染错误会拒绝等待中的请求。加载时可能需要等待后续帧。请处理 Promise 拒绝，避免在逐帧回调中无界排队。

### 对象事件

- `onPointerDown`、`onPointerUp` 对应桌面主键，`onDoubleClick` 依据 NSH 的连续点击次数，第二次点击仍触发 `onClick`。右键用 `onContextMenu`。滚轮用 `onWheel`，事件含 `wheelDelta` 和 `wheelMode`，在处理函数中调用 `stopPropagation()` 可阻止当前滚轮操作继续控制轨道相机。
- 在 `onPointerDown` 中调用 `e.setPointerCapture()` 使后续移动和释放交给当前节点。调用 `e.releasePointerCapture()` 可提前解除，主键释放和对象卸载也会结束捕获。捕获范围是画布接收到的单鼠标事件。
- 注册 `onDragStart`、`onDrag` 或 `onDragEnd` 可自动捕获。移动超过 4 个逻辑点开始拖拽，抑制点击和相机旋转。捕获期间 `position` 是按下时的命中点，`screen` 是当前逻辑坐标，`dragDelta` 为从起点累计的世界位移，平面平行于按下时的视口。用初始位置加累计位移，存在父级变换时先换算到父坐标系。

## 物理、粒子和立体文字

```tsx
<Canvas3D onInspect={items => objects.set(items)}>
  <Camera3D position={[0, 0, 7]} />
  <Text3D id="title" text="NSH" position={[0, 2, 0]} height={0.65} depth={0.18} />
  <Physics gravity={[0, -9.81, 0]} paused={paused()}>
    <RigidBody id="ball" position={[0, 1, 0]} radius={0.45} reset={reset()}>
      <Sphere radius={0.45} color="#F5A14C" />
    </RigidBody>
    <RigidBody type="fixed" position={[0, -1, 0]} size={[5, 0.2, 2]}>
      <Box size={[5, 0.2, 2]} />
    </RigidBody>
  </Physics>
  <ParticleEmitter position={[1, 0, 0]} count={240} lifetime={1.2} loop color="#60F6CD" />
</Canvas3D>
```

- 每个画布共享一个物理世界。可选的 `Physics` 最多一个，默认重力为 [0, −9.81, 0]。暂停只影响刚体。动态物体休眠后可停止按需绘制。建议采用米、秒和弧度，保持父级坐标系静止，避免在刚体上同时使用变换补间。
- `RigidBody` 默认动态，`type="fixed"` 固定位置。碰撞体独立于子网格，默认单位立方体。`size` 给出盒子全长，设置 `radius` 时改用球体，尺寸范围 0.001 到 1000。初始 `velocity` 和 `angularVelocity` 默认全零，向量各分量及重力分量绝对值最多 1000。`restitution` 为 0 到 1，默认 0。`friction` 为 0 到 10，默认 0.5。修改刚体参数或递增 `reset` 会恢复声明的初始姿态和速度。无关的场景更新保留当前运动状态。
- `ParticleEmitter` 默认一次发射 256 个粒子。`loop` 将发射分散到每个生命周期并循环，`restart` 变化时重新发射。每画布最多 16 个发射器，`count` 为 1 到 8192，`lifetime` 为 0.05 到 60 秒，默认 1。初速度 `speed` 为 0 到 1000，默认 1。球形发射区 `radius` 默认 0.1，范围 0.001 到 1000。朝向相机的粒子边长 `size` 默认 0.05，范围 0.001 到 100。可设置 `acceleration`、十六进制 `color` 和随机种子 `seed`。单个粒子不参与拾取或刚体碰撞。
- `Text3D` 生成以字形包围盒为中心的挤出网格，支持变换、材质颜色、相机聚焦和拾取。`height` 默认 1，`depth` 默认 0.1，两者范围 0.001 到 100。仅支持 Bevy 内置字体覆盖的单行文字，最长 64 个字符且最多 10 万个顶点，不提供纹理 UV。中文和屏幕标注使用 `Label3D`。
- 画布第一次挂载模拟组件时启用相应插件。若此时已有普通场景，会重建一次 Bevy 世界并重放最新声明。需要保留运行状态时请在初始场景就挂载 `Physics`。

### 场景调试和动画定位

`Canvas3D.onInspect` 返回按注册顺序排列的 `SceneObjectInfo[]`，包含对象 ID、可选父级 ID、类型、世界位置和继承可见性。刚体还报告线速度和休眠状态。建议设置唯一的字符串 ID。实例批次和 glTF 模型各返回一条记录。运动时约每 150 毫秒采样一次，静止时补发最后状态。没有订阅时不采集。面板示例见 [Simulation.tsx](../examples/playground/src/Simulation.tsx)。

`GLTFModel` 的 `animation.time` 以秒为单位，在值变化、切换片段或重播时定位，超出片长时取片尾。用 `animation={{ clip: "Disassemble", playing: false, time: 1 }}` 查看第 1 秒的姿态。两个播放中的片段可通过 `fadeMs` 交叉淡化，默认直接切换，最长 60000 毫秒。过渡中暂停时保留目标片段的当前时间，结束混合。

## 扩展机制与自定义材质

内置的 `turntable`、`bands` 和 `duotone` 均由原生插件注册。名称区分大小写。每个调用的参数需能序列化为 JSON，更新时传入新对象。名称、参数类型或范围无效时，画布通过 `onFault` 报告错误，修正声明后可以再次提交。

```tsx
import { Box, Canvas3D, NativeComponent, PostProcess, RenderTexture, ShaderMaterial, Sphere } from "nsh-bevy";

function Preview() {
  return <Canvas3D>
    <NativeComponent name="turntable" params={{ angle: 0.4 }}>
      <Sphere radius={0.9}>
        <ShaderMaterial name="bands" uniforms={{ color: "#1B5F89", accent: "#6CF1D1", frequency: 3 }} />
      </Sphere>
      <Box position={[1, 0.4, 0]} size={[0.3, 0.3, 0.3]} color="#FFA450" />
    </NativeComponent>
    <Box position={[2.4, 0, 0]} size={[2, 2, 0.1]}>
      <RenderTexture position={[0, 0.5, 4]} width={512} height={512} />
    </Box>
    <PostProcess name="duotone" uniforms={{ dark: "#21163A", light: "#FFB477", strength: 0.7 }} />
  </Canvas3D>;
}
```

| 组件 | 约定 |
| --- | --- |
| NativeComponent | 具备 Group 的变换、层级、引用和事件能力。指定 name 和可选 params。内置 turntable 用 angle 设置局部 Y 轴转角，speed 为每秒弧度，默认均为 0，转速绝对值最多 100。该组件控制自身旋转，其他旋转可放在父组。连续转动时设 Canvas3D 的 renderMode 为 always。 |
| ShaderMaterial | 作为 Box、Sphere 或 Mesh 的唯一材质子组件。内置 bands 需要 color、accent 和 frequency，颜色为 #RRGGBB，频率 0.01 到 512，条纹沿世界坐标分布。 |
| PostProcess | 作用于主相机，每画布至多一个。内置 duotone 需要 dark、light 和 strength。两色按亮度混合，强度 0 到 1。移除组件即可关闭。 |
| RenderTexture | 作为 Box、Sphere 或 Mesh 的唯一材质子组件。position 为副相机世界坐标，target 默认原点，二者不可重合。fov 为 0.05 到 3 弧度，默认 π/4。background 默认 #101827。width、height 独立取 16 到 1024 的整数像素，默认均为 512。 |

自定义材质和渲染纹理与 `material` 属性及 StandardMaterial 子组件互斥，卸载后恢复基础材质。RenderTexture 要求 Mesh 提供 UV，每画布最多四个副相机。副相机仅渲染同画布普通场景层，排除所有显示渲染纹理的表面，避免相互采样。每个屏幕会增加一次场景渲染，其图像独立于文件贴图预算。点击屏幕命中承载表面，不会把事件传给副相机看到的物体。

自定义名称需要宿主链接对应的 Rust 插件。[原生插件接入](extensions.md) 说明注册、验证和生命周期。TSX 只传名称与参数，着色器随原生代码编译或通过插件配置的 Bevy 资源加载。

## 资源预加载和实例更新

在 `Canvas3D` 子组件初始化时调用 `useGLTF("pump.glb")` 或 `useTexture("weave.png")`。返回的 `AssetResource` 提供相对路径 `src`、响应式 `state()` 和 `error()`。状态从 `loading` 变为 `ready` 或 `error`，异步失败时可读取错误文字。路径和预算在场景提交时校验，无效声明走 `Canvas3D.onFault`。路径在挂载时确定，切换文件需重新挂载调用组件。

预加载不会显示模型，也不会阻塞其他对象的交互。glTF 就绪表示文件及依赖已加载，具体场景和节点仍由 `GLTFModel` 挂载后通过 `onLoad` 报告。将 `model.src` 传给 `GLTFModel`，将 `texture.src` 传给材质。纹理第二参数默认 `"color"`，法线及金属粗糙度图用 `"data"`，环境图用 `"panorama"`。同画布、同路径、同用途共享资源。卸载组件会释放它持有的引用。

每个画布最多挂载 64 个预加载声明。预加载纹理和正在使用的材质共用 `SceneBudget.textures`，最多 32 个路径与用途组合。预加载 glTF 计入 `PerformanceStats.models` 资产数，挂载模型才计入 `SceneBudget.models` 与 `FrameInfo.count`。

```tsx
import { Instances, type InstanceUpdate, type MeshData, type Vec3 } from "nsh-bevy";

const triangle: MeshData = { positions: [[-0.5, -0.5, 0], [0.5, -0.5, 0], [0, 0.5, 0]] };
const centers: Vec3[] = [[-1, 0, 0], [1, 0, 0]];
const colors = ["#36CDBE", "#5DA9FF"];
const raised: InstanceUpdate[] = [{ index: 1, position: [1, 1, 0], scale: 1.2, color: "#FF853E" }];

function Pair(props: { selected: boolean }) {
  return <Instances geometry={triangle} positions={centers} colors={colors}
    updates={props.selected ? raised : undefined} />;
}
```

| Instances 参数 | 约定 |
| --- | --- |
| positions、shape、size | 每项为局部坐标。默认单位方块，可选球体。size 为基础三轴尺寸，默认 [1,1,1]。单画布合计最多 50000 个成员。 |
| geometry | 共享一份 MeshData，优先于 shape。格式和校验同 Mesh，贴图需要 UV。每批只计一次自定义顶点预算，size 逐轴缩放原始网格。 |
| rotations、scales、colors | 可分别省略。传入的数组与 positions 等长。每项依次使用 XYZ 欧拉弧度、标量或三轴缩放、#RRGGBB 基色。每轴缩放绝对值在 0.001 到 1000 之间。 |
| updates | 当前覆盖列表。index 从 0 开始、不可重复或越界。可独立指定 position、rotation、scale、color。省略的字段使用基础值，移除一项即还原该成员。 |

组件自身的变换作用于整批。点击和射线仍返回成员的 `instanceIndex`。用新数组表示变化，保留其余数组引用。原生端确认前一版后，单项移动只需发送覆盖项，纯改色不传坐标。每次传输当前整份覆盖列表，适合少量变化。大范围重排请替换基础数组。连续修改若合并到尚未确认的版本，桥接层会自动重发完整快照。不同颜色可能拆分绘制，颜色种类多时应结合实际场景测量。

## 自定义几何体与贴图

以下示例使用宿主 `assets/weave.png` 和 `assets/softbox.hdr`。可以从 [playground/assets](../examples/playground/assets) 复制。沿 Z 轴看向原点时，橙色轨迹在三角形前方。

```tsx
import { Camera3D, Canvas3D, EnvironmentMap, Line, Mesh, StandardMaterial } from "nsh-bevy";

export function Surface() {
  return (
    <Canvas3D onFault={message => console.error(message)}>
      <Camera3D position={[0, 0, 5]} />
      <EnvironmentMap src="softbox.hdr" intensity={680} />
      <Mesh id="panel" positions={[[-1,-1,0], [1,-1,0], [0,1,0]]}
        uvs={[[0,1], [1,1], [0.5,0]]} onClick={e => console.log(e.id)}>
        <StandardMaterial map="weave.png" repeat={[2, 2]} clearcoat={0.4} />
      </Mesh>
      <Line id="route" points={[[-1,0,0.1], [0,0.3,0.1], [1,0,0.1]]}
        color="#FF7429" width={0.04} onClick={e => console.log(e.id)} />
    </Canvas3D>
  );
}
```

| 组件 | 输入与边界 |
| --- | --- |
| Mesh | positions 为 3 到 100000 个局部 Vec3。indices 是从 0 开始的三角形索引，最多 300000 项，省略则每三个连续顶点构成一个三角形。从正面观察顶点为逆时针，不接受退化三角形。 |
| Mesh | normals 和 uvs 与 positions 等长。省略法线时生成平滑法线，硬边和 UV 接缝需复制顶点。使用贴图时必须提供 uvs，组件由 UV 和法线生成切线。 |
| Line | points 为 2 到 8192 个局部 Vec3。closed 默认为 false，闭合时至少三个点，末尾无需重复起点。禁止相邻重合和原路折返。width 为缩放前的直径，默认 0.03，范围 0.0001 到 1000。支持 color 和 opacity，使用不受灯光影响的实体管状网格。 |
| EnvironmentMap | 每画布至多一个。src 为宽高比 2∶1 的等距柱状全景图，最小 64 × 32。intensity 默认 800，brightness 默认 0，即仅提供光照并保留画布底色。二者范围 0 到 100000。rotation 绕 Y 轴旋转，单位弧度，默认 0。 |

Mesh 和 Line 均支持 Group、变换和对象事件。每个组件计为一个对象。每画布最多 300000 个自定义顶点，包含线条展开后的顶点。局部坐标与 UV 分量绝对值不超过 10000。将数组视为只读，更新几何体请替换数组。射线按三角形判定命中，不检查纹理逐像素的透明度。

### StandardMaterial 贴图与表面参数

在 Box、Sphere、Mesh、Instances 和 ModelNode 上使用 `material` 或一个 `StandardMaterial` 子组件。覆盖导入的 glTF 材质时，原始网格需具备对应的 UV，使用法线贴图还需要切线。

| 参数 | 说明 |
| --- | --- |
| map、emissiveMap | sRGB 颜色和发光贴图，分别与 color、emissive 相乘。有发光贴图时 emissive 默认白色。emissiveIntensity 默认 1，范围 0 到 1000。 |
| normalMap、metallicRoughnessMap | 线性数据。前者为切线空间法线，后者用绿色通道乘 roughness，蓝色通道乘 metalness。需要金属效果时显式设置 metalness，默认值为 0。 |
| repeat、offset | 四张图共用 UV 变换，先缩放后偏移。默认 [1,1] 与 [0,0]。缩放分量绝对值为 0.001 到 1000，偏移分量绝对值不超过 10000。 |
| reflectance、clearcoat、clearcoatRoughness | 非金属反射、透明涂层强度和涂层粗糙度，范围 0 到 1，默认 0.5、0、0.5。 |
| alphaCutoff、doubleSided、unlit | 指定 0 到 1 的阈值时使用透明裁剪。未指定时 opacity 小于 1 才开启混合。后两项分别启用双面显示和无光照着色，默认关闭。 |

路径使用宿主 assets 下的相对路径和正斜杠。支持 PNG、JPG 和 JPEG，全景图还支持 Radiance HDR。宽高各不超过 4096，解码分配预算为 128 MiB。每画布最多 32 个路径与用途组合。同一张图分别作为颜色与线性数据使用会占两份。加载期间保留上一帧场景，出错查看 onFault，修正路径或参数后重新提交。详见[材质工坊](../examples/playground/src/Workshop.tsx)。

## 多画布和渲染恢复

一个窗口内可以并排挂载多个 Canvas3D，各自需要非零的布局尺寸。使用不同的 testID，每个画布各自创建相机控制器。业务对象 id 和原生场景序号按画布隔离，可在不同画布使用相同的 id。详情见[双画布示例](../examples/playground/src/Compare.tsx)。

```tsx
import { signal } from "nsh";
import { Box, Canvas3D, type RendererState } from "nsh-bevy";

export function Preview() {
  const recover = signal(0);
  function status(info: RendererState) {
    console.log(info.generation, info.state, info.message);
  }
  return (
    <Canvas3D recover={recover()} onRendererState={status}
      onFault={message => console.error(message)}>
      <Box id="part" onClick={() => recover.update(n => n + 1)} />
    </Canvas3D>
  );
}
```

示例通过点击方块演示重建。业务中请把 `recover.update(n => n + 1)` 绑定到画布外的重试按钮，避免出错后无法点击。计数从 0 开始，每次递增触发一次重建，连续修改可能合并。重置视角仍用 `reset` 或 `camera.reset()`。

| RendererState.state | 处理方式 |
| --- | --- |
| ready | 当前一代首次完成场景提交。generation 从 1 开始，重建递增，卸载后重新挂载从 1 开始 |
| recovering | 已开始重建，等待 ready。异步模型可能仍在加载 |
| failed | 初始化失败或当前画布发生渲染错误。保留诊断信息，修复原因后递增 recover |
| deviceLost | 共享设备已失效。停止对旧设备提交，不循环重试。宿主需要提供新设备，无法继续调度时须重新启动应用 |

- failed 和 deviceLost 带可选 message，并继续通过 onFault 兼容已有调用方。场景参数错误、模型加载失败仍使用 onFault 或 onError，修正输入即可，无需重建设备。
- 重建会重新应用最近通过校验的场景、相机取景、环绕状态与场景转角。glTF 重新加载，onLoad 可能再次触发。动画按声明重新开始。未处理的拾取请求和未完成的基准测量会丢弃，请递增 run 重新测量。
- 各画布共享 NSH 设备和队列，分别持有 Bevy 世界和模型资产。多画布会增加内存与渲染负载。不同画布并发时 GPU 队列区间可能包含其他提交。

## 性能监控和基准测试

```tsx
import { signal } from "nsh";
import { Canvas3D, Box, type Benchmark, type PerformanceStats } from "nsh-bevy";

export function Probe() {
  const command = signal<Benchmark>({ run: 1, warmup: 5, frames: 30 });
  function report(s: PerformanceStats) {
    console.log(s.run, s.fps, s.cpuMs, s.p95Ms, s.gpuSpanMs);
  }
  return (
    <Canvas3D renderMode="demand" benchmark={command()}
      onStats={report} onBenchmark={report} onFault={console.error}>
      <Box />
    </Canvas3D>
  );
}
```

- `renderMode` 默认为 `"demand"`。静止后停止连续绘制。动画、加载、必要补帧和测试期间仍调度画面。`"always"` 可持续刷新静态场景，方便观察稳定负载。
- `onStats` 在持续渲染时约每 500 毫秒报告一次，休眠时回报最后一组数据。实时事件 run 为 0。仅监听不会启动连续渲染。关闭监听并取消测试后释放计时缓冲。
- `benchmark` 的 run 使用递增正整数，例如再次调用 `command.set({ run: 2 })`。场景就绪后，默认预热 5 帧，采集 30 帧。warmup 范围为 0 到 600，frames 为 1 到 3600，超出范围会截断。采样期间暂缓实时回调，完成时通过 `onBenchmark` 回报一次。移除命令或设置 run 为 0 可取消。采样中途改变负载或尺寸会混合结果，应以新 run 重新测量。遇到错误请处理 onFault 并在恢复后换新 run。
- 复测时固定构建配置、相机、场景、尺寸与供电模式，每档运行三次，分别比较各指标的中位数。无界面模式下 FPS 受宿主调度影响。计时本身有开销，不用绝对 FPS 作为跨机器的测试阈值。

| PerformanceStats 字段 | 含义 |
| --- | --- |
| run、frames、fps、idle | 运行编号、帧数、按首末帧开始时间间隔计算的渲染速率、是否休眠。单帧或休眠时 fps 为 0 |
| cpuMs、p95Ms、cpuSamplesMs | 原生渲染回调的平均和第 95 百分位毫秒数，以及最近最多 30 帧的有序耗时。包含 Bevy 更新和提交，排除 TSX 准备、回调前的解码和窗口呈现 |
| gpuSpanMs | 最近一次已异步读回的 GPU 队列时间戳区间，单位毫秒。两次提交之间可含空闲或共享队列工作，不能当作纯着色耗时。无样本或缺少时间戳能力时为 null |
| syncMs、full、changedNodes、positionsSent | 最近一次原生场景解码、校验及应用总毫秒数，是否全量，新增、修改和删除的节点合计，跨桥传送的三元组数量。与 GPU 上传量不同 |
| pickUs | 最近一次原生拾取耗时，单位微秒。未拾取时为 null |
| width、height、adapter | 物理像素宽高和 GPU 名称 |
| instances、batches、entities | 批量成员、批次、Bevy 主世界实体数，包含内部实体 |
| meshes、materials、images、models、clips | 主世界网格、标准材质、图像、glTF 和动画片段资产数量。包含引擎默认资源，用同一画布的空场景作为基线，无法直接推算显存 |

运行 `.\dev.ps1 bench` 时，Rust 在同一场景上对照线性扫描和 BVH。每档先单独记录一次包含建树的 cold_us，再用 40 条固定射线核对命中成员并报告中位数和 P95。实验室测试会另行输出当前设备和画布采样，截图在 `examples/playground/.nsh/lab-*.png`。

实例更新基准在 10000 个成员中反复移动最后一个，分别用整组坐标和单项覆盖提交。每种方式预热 5 次，取 31 次的中位数和 P95。计时从 Rust 读取已构造的场景补丁到 ECS 更新完成，排除 JS 构造、跨桥传输、建树和 GPU 绘制。

`ExtensionBench.test.tsx` 在固定尺寸画布上依次测量标准材质、条纹材质、条纹加副相机与双色调、卸载后恢复标准材质四种状态。每种状态预热 12 帧，采样 60 帧。记录 CPU、GPU 队列区间和资产计数，检查副相机图像已创建、卸载后图像和标准材质数量恢复。计数只反映 Bevy 主世界的对应资产。

`SimulationBench.test.tsx` 以相同的预热和采样帧数，依次测量 24 个暂停刚体、24 个动态刚体、动态刚体叠加容量为 1024 的循环粒子、卸载粒子并复位刚体四种状态。随后重复装卸粒子，检查实体数量恢复，第二次卸载后图像缓存不再增长。测量会强制请求绘制，暂停一组的帧率不代表静止场景会持续刷新。

## 本地验证

Windows 上可直接运行 `.\dev.ps1 verify` 完成下列检查。该命令还覆盖应用实验室的九个场景和画布采样比对。独立源码包的验证另见[本地分发](distribution.md)。

在宿主机器安装项目约定的 NSH CLI、Rust MSVC 和 Windows SDK，确认支持 DX12。从仓库根目录运行以下命令。TypeScript 命令使用可用的本地 tsc，不需要更改全局配置。

```powershell
.\dev.ps1 check
tsc -p tsconfig.json --noEmit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
.\dev.ps1 test
```

[类型测试](../tests/public-api.ts)覆盖常用的组件组合、只读坐标和事件字段，也拒绝缺少片段的动画、错误坐标长度和不支持的形状。Windows 测试覆盖以下场景。

- App.test 验证场景入口、播放和重置。
- Lighting.test 从 GLB 中读取 Disassemble，检查播放、暂停、按秒定位、回到首帧、阴影、辅助线和光源切换。
- Simulation.test 验证落球碰撞、休眠、粒子开关、重置、立体文字拾取与调试器聚焦。
- Field.test 将阵列从 256 个扩到 10000 个，核对中心成员索引、共享材质和缩容。
- Performance.test 验证增量改色、按需与持续切换、固定帧数采样、释放与恢复实例。
- Runtime.test 验证帧订阅、按 ID 查询、原生补间、批量写入、恢复最新声明和旧句柄失效。verify-frames.ps1 对比暂停后护罩升降的画布采样。
- Navigation.test 验证两种投影、画布和世界射线、多个并发请求、事件冒泡、右键、越过零件边缘的拖拽和相机聚焦。截图脚本检查捕获时相机保持不动。
- Resources.test 验证预加载、挂载和卸载模型、共享纹理预算、单项更新的坐标数及射线命中。截图脚本检查移动、还原和应用资源前后的画布。
- Extensions.test 验证原生组件、材质参数、屏幕视角、拾取、后处理、主题和画布重建。截图脚本检查切换效果与恢复画面。
- Workshop.test 验证索引网格、贴图、环境光照、发光、轨迹和深浅主题。verify-workshop.ps1 只比较三维区域。
- Compare.test 验证相机隔离、重建、尺寸变化、右侧重新挂载和明暗主题。verify-compare.ps1 分开比较左右画布。
- dx12_recovery 在测试私有的 DX12 设备上验证单画布错误、共享设备失效和切换设备后的逐像素一致性。
- Render.test 覆盖 glTF 重挂载、嵌套变换、拾取、节点覆盖及相机聚焦。

[截图检查脚本](../examples/playground/scripts/verify-frames.ps1)在 Windows 测试后自动运行。它只比较左侧画布采样点，检查暂停和恢复的一致性以及预期的画面变化。若调整画布比例、相机位置、片段时长或演示内容，需重新核对采样范围和测试预期。它不能证明 GPU 合批次数或帧率。

## 独立工程复查

在另一份 NSH 应用中通过 `nsh add --path C:/nsh-bevy` 引入包。按需复制示例的 `assets/pump.glb`、`weave*.png` 和 `softbox.hdr` 作为测试数据，无需复制 Rust 文件或 TSX 实现。以下步骤可分别检查帧调度、实例隔离和场景切换。

1. 生成 64 × 64 的方块阵列，使用一个 Instances。期望 count 和 instanceCount 均为 4096，batchCount 为 1。对倾斜视角要考虑前排遮挡。
2. 卸载阵列并挂载泵组。期望 count 为 1，两个批量计数均为 0。onLoad 应返回 Disassemble 和 Inspect 两个片段。
3. 以 `animation={{ clip: "Inspect", loop: false }}` 播放一次。Inspect 结束时泵组保持展开，方便验证停帧。将 playing 设置为 false 并递增 restart，确认初始画面恢复。Disassemble 会自行返回原始位置，适合循环演示。
4. 切回阵列并重复点击。验证回调只来自当前挂载的实例。

## 应用边界

当前验证范围为 Windows x64、DX12、单画布及同窗双画布、本地模型和本地路径依赖。未验证跨平台后端、多窗口、真实驱动重置后宿主的自动恢复、蒙皮和形变拾取。含纹理或外部缓冲区的 glTF 必须保留原始目录结构。尚未发布任何包。
