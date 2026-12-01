# 待决清单

- [ ] **确认 Windows 开发环境** | Win32 无法在 macOS 编译运行；需物理机/虚拟机/云主机 | 人
- [ ] NovaKit IPC 服务端 | D-08 要求 NovaKit 侧实现命名管道服务，Desop 先做客户端 + 降级 | 人
- [ ] 视觉基准图收集 | macOS 各部件截图作为 0B.6 对比基准 | 人
- [ ] 壁纸场景格式设计 | 不复刻 WE 的 scene.pkg，需自己定 JSON 格式 | 人
- [ ] 通知转发方案 | 是否接管 Windows 通知中心，还是只做自己的通知 | 人
- [ ] 最小化到 Dock 方案 | 拦截他人 WndProc 不可靠（需全局钩子注入），是否接受「隐藏 + 记状态」降级 | 人
- [ ] 多屏逐屏 WorkerW | 旧版 Windows 每显示器一个 WorkerW，需为每屏建一个壁纸窗口；现代 Windows 一个 WorkerW 铺虚拟屏即可。用 `platform::win32::desktop_embed::workerw_count()` 在目标机确认 | 人+机
- [ ] TaskbarCreated 消息升级 | 当前用 2s 轮询 IsWindow 兜底；若要毫秒级恢复，需建隐藏窗口接收 `RegisterWindowMessageW("TaskbarCreated")` 广播 | 人
- [ ] 壁纸窗口透明通道 | M1 探针不启用 `transparent`（tauri 2 在 Windows 需 `unstable` feature）；M5 渲染视频/网页壁纸时再评估 | 人
- [ ] Dock 窗口透明与毛玻璃 | 当前 Dock 是不透明窗口内画圆角底，窗口本身没有 `transparent`；真正 mac 风需要 tauri 的 `unstable` 特性 + `transparent(true)`，M6 主题阶段评估 | 人
- [ ] Dock 窗口热重建 | 位置/尺寸改动目前要重启应用才移动窗口；需要「销毁 dock 窗口 → 按新度量重建」，注意别打断前端状态 | 人
- [ ] T-M2-14 完整方案 | 当前是「隐藏 + 恢复」降级；真正的最小化动画需要全局钩子 DLL 注入（改目标进程 WndProc），稳定性风险高，是否投入由人决定 | 人
- [ ] Dock 分组展开动画 | 分组折叠已可用，但展开是从堆叠图标直接切换成多个图标，没有 fan-out 动画 | 人
- [ ] 小组件区域上报节流 | 前端每次 state 变化都 `part_widgets_region`，拖动时每帧一次 `SetWindowRgn`；低端机可改为「拖动中只上报并集包围盒，松手再发精确区域」 | 人
- [ ] 任务栏状态监听升级 | 手册要求监听 `TaskbarCreated` 广播；当前 1s 轮询已覆盖，若要亚秒级恢复需自建隐藏窗口接广播 | 人
- [ ] 菜单栏窗口透明 | 菜单栏窗口目前不透明（`transparent` 需 tauri unstable），毛玻璃靠 CSS 模拟；M6 主题阶段与 Dock 一起评估 | 人
- [ ] 应用菜单深度 | T-M3-03 只取一级菜单（`GetMenu` 前 N 项）；子菜单展开、图标列、禁用项灰显尚未做，需 `MENUITEMINFOW` 全量读取 | 人
- [ ] 灵动岛媒体事件源 | T-M4-04 的「媒体播放」目前只有 `part_island_notify` 推送通道；真实来源要 GSMTC（`GlobalSystemMediaTransportControlsSessionManager`，WinRT），是否引入 windows-rs 的 WinRT 层待人决定 | 人
- [ ] Windows 通知接管 | T-M4-05 手册允许「自建」，当前是自建通道；若要与系统通知合流需 `UserNotificationListener`（要求用户授权 + 打包声明）| 人
- [ ] 灵动岛窗口透明 | 胶囊是「窗口内画黑底圆角」，窗口本身不透明（`transparent` 需 tauri unstable）；真圆角要 `SetWindowRgn`/DWM 圆角，M6 与 Dock/菜单栏一起做 | 人
- [ ] 文件托盘真实拖出 | 现在「拖出」= 写剪贴板 + 资源管理器定位；真正的拖放要自己实现 `IDataObject` + `DoDragDrop` 模态循环 | 人
- [ ] 触控板三指/四指手势原生解析 | T-M4-09/10 当前用全局快捷键（`Ctrl+Alt+Space`、`Ctrl+Alt+←/→`）代替手势；原生手势要读精密触控板的 `WM_INPUT` HID 报告，各厂商报文格式不同，Windows 也没有公开的三指手势 API | 人
- [ ] 调度中心实时缩略图 | 现在是 `PrintWindow` 抓的静态 PNG（DWM 缩略图是窗口级合成，无法塞进 WebView DOM）；要实时预览需建原生子窗口 + `DwmRegisterThumbnail`，或用 `Windows.Graphics.Capture` 抓帧推给前端 | 人
- [ ] 缩略图抓取超时保护 | `PrintWindow` 对无响应的目标窗口会阻塞抓取线程；当前只在打开面板时抓且有条数预算，仍未设超时。需要「每张图放独立线程 + 500ms 超时丢弃」 | 人
- [ ] 资源管理器右键菜单升级 | 当前是 HKCU 静态动词（`*\shell\Desop`），只有一条命令、无子菜单；多级菜单/仅特定扩展名/动态项需要 `IExplorerCommand` COM 扩展（要注册 DLL）| 人
- [ ] 4K 视频硬解实测 | T-M5-03 现走 WebView2 `<video>`（Chromium 硬解）；手册要求 CPU < 15%，目标机实测若超标再启用 `renderer_video` 里的 MF/D3D11 原生管线 | 人+机
- [ ] 壁纸窗口真透明 | 已加 `transparent(true)`，但 tauri 2 在 Windows 需 `unstable` feature 才彻底生效；目标机确认无黑底 | 人+机
- [ ] 多屏逐屏壁纸窗口 | 后端已有 `EngineSlot` 每屏配置，前端仍只有 1 个覆盖主屏的窗口；M6 多屏阶段按 `available_monitors` 逐屏建窗 | 人
- [ ] 场景 WebGL 后端 | 当前 Canvas 2D；粒子 >2000 或图层 >20 时考虑切 WebGL（`renderer_scene` 已按图层抽象，替换渲染器不动格式） | 人

## M6 遗留
- 壁纸窗口的逐屏实例：`displays` 已有逐屏配置，但壁纸仍只建 1 个窗口（与 M5 同一偏差）。真正逐屏要 `wallpaper-{id}` 多窗口 + `EngineSlot.monitor` 一一对应。
- 高对比主题的实际 Windows 系统色取自 `SystemParametersInfo`，目前是内置黄黑配色，未跟随系统对比度主题。
- 快照没有「差异预览」：应用前看不到哪几项会变，误点会覆盖当前布局。
- 主题令牌未覆盖 `Mission`/`Wallpaper` 的 Canvas 内部绘制色（指针、粒子），它们读的是传入的 hex 参数。

## M7 遗留
- NSIS 实机安装未验证：`installMode=currentUser` 是否真的不弹 UAC、语言选择器是否出现、卸载项是否进「已安装的应用」，都需要 Windows 11 实机跑一次。
- 绿色版 zip 未实测：`xtask package --green` 在 macOS 上能组装目录，但 zip 封装与 Windows 上中文路径运行要目标机验证。
- 守护进程实机指标：「强杀 3 秒内拉起」依赖 1s 轮询 + 2s 等待，实际调度延迟未测；`DETACHED_PROCESS` 下 watchdog 是否随主进程继承控制台也需确认。
- 更新链路只做了代码路径：GitHub API 返回体、`curl` 下载、`.bat` 替换在目标机跑一遍才算通；未做增量更新（每次都整包 ~10MB）。
- 右键菜单动词只有一条命令（「用 Desop 打开」），没有子菜单/多命令；要做动态项需 `IExplorerCommand` COM 扩展。
- 便携模式与安装模式互斥检测：目前只按 `desop-portable.txt` 判断，若用户把标记文件放进安装目录，配置会「搬家」且旧配置不迁移。
- 向导里改 Dock 位置需要重启生效（窗口几何在启动时定），未做热重建（与 TODO 里「Dock 窗口热重建」同源）。
- 未做代码签名：SmartScreen 首次运行会拦；正式分发前需 EV/OV 证书。
