# 键盘重构技术选型与系统架构设计方案

本方案旨在为 `mousemaster` 的键盘逻辑重构提供技术选型建议与底层架构设计。我们的目标是实现系统级的 Vim 多模式（Normal/Insert）、支持用户自定义的键位映射引擎、在 Insert 模式下模拟 Vim 编辑逻辑，并为未来系统级 Copilot 预留接入层。

---

## 一、 核心需求拆解与技术挑战

1. **多模式切换与按键拦截 (Modal Hooking & Interception)**
   - **Insert 模式**：按键透明透传给系统/活跃应用。需拦截特定组合键（如 `Esc`、`Ctrl+[`）用于切回 Normal 模式。
   - **Normal 模式**：完全拦截（吃掉）普通字符输入，防止其输出到活跃应用中，同时将按键序列输入状态机执行指令。
   - **技术挑战**：需要低延迟（<5ms）的系统级键盘钩子，且在模拟按键发送时要避免“死循环钩取”（即自己发送的模拟按键又被自己的钩子拦截）。

2. **支持用户自定义的键位映射引擎 (Mapping Engine)**
   - 需要解析类似 `.vimrc` 或 `mousemaster.properties` 的配置，构建**前缀键状态机（Prefix Key State Machine）**。例如按下 `d` 后等待下一个键，若为 `w` 则触发“删除单词”指令，若等待超时或按下其他键则复位。

3. **系统级 Vim 编辑逻辑模拟 (System-Wide Vim Editing)**
   - **局限性**：因为是系统级工具，我们无法像真正的 Vim 文本编辑器那样直接操作内存中的文本缓冲区（Text Buffer）。
   - **解决方案**：
     - **方案 A（按键宏模拟 - 推荐）**：将 Vim 指令翻译为通用 OS 快捷键。例如：
       - `w` (单词前进) $\rightarrow$ `Ctrl + RightArrow`
       - `b` (单词后退) $\rightarrow$ `Ctrl + LeftArrow`
       - `dw` (删除单词) $\rightarrow$ `Ctrl + Shift + RightArrow` $\rightarrow$ `Backspace`
       - `dd` (删除整行) $\rightarrow$ `Home` $\rightarrow$ `Shift + End` $\rightarrow$ `Backspace`
       - `u` (撤销) $\rightarrow$ `Ctrl + Z`
     - **方案 B（UI Automation 辅助）**：通过 Windows UI Automation (UIA) 或 Active Accessibility 获取当前输入框的文本及光标位置，计算精确偏移后进行修改。这在支持 UIA 的应用（如 Word、Notepad）中效果极佳，但在终端、游戏或部分 Electron 应用中会失效。因此通常需要以方案 A 为主，方案 B 为辅。

4. **系统级 Copilot 接入能力 (System-Level Copilot)**
   - 捕获用户在输入过程中的上下文（最近输入的 $N$ 个字符）。
   - 在光标（Caret）附近渲染一个半透明的 AI 建议浮窗（Inline Overlay）。
   - 按下特定键（如 `Tab`）时，自动模拟按键将 AI 补全的内容写入目标应用。

---

## 二、 现代开源库与参考项目选型

按不同编程语言和生态，我们整理了如下现代开源库与参考项目：

### 1. 键盘监听与拦截底层 (Low-Level Input Hook)

| 语言 | 库名称 / API | 特点与适用场景 | 优缺点分析 |
| :--- | :--- | :--- | :--- |
| **Rust** | **`windows-sys` / `winapi`** | 直接调用 Windows 原生 `SetWindowsHookExW(WH_KEYBOARD_LL)`。 | **优**：极致性能，无任何额外开销，完全掌控拦截行为。<br>**缺**：需编写较多平台相关的 unsafe 代码。 |
| **Rust** | **`rdev`** | 跨平台的监听/模拟按键库。 | **优**：开箱即用，支持多平台。<br>**缺**：在 Windows 上做按键拦截 and 修改的支持较弱，不如直接调 Win32 API 灵活。 |
| **Rust** | **`SharpHook`** | 基于 `libuiohook` 的跨平台钩子。 | **优**：封装良好，支持 C/C++/Java/Go/C# 等多语言绑定。 |
| **Java** | **`JNA (jna-platform)`** | `mousemaster` 当前使用的方案，通过 JNA 调用 Windows API。 | **优**：无需重写 Java 代码，能通过 GraalVM 打包成原生 EXE。<br>**缺**：JVM 垃圾回收可能带来微小的输入卡顿，GraalVM 原生反射配置较繁琐。 |
| **C/C++** | **`Interception`** | 驱动级别的输入拦截驱动（Francisco Lopes 开发）。 | **优**：可以在极低底层拦截并修改按键，甚至可以绕过免除用户态 Hook 的防作弊系统或管理员权限窗口。<br>**缺**：需要用户安装签名驱动，分发成本高，有安全隐患。 |

### 2. 参考项目 (Reference Architecture)

如果你想参考已有的优秀实现，以下项目非常值得学习：

- **[kanata](https://github.com/jtroo/kanata) (Rust)**:
  - **简介**：目前最火的跨平台键盘重映射工具，被誉为“键盘的软件级 QMK”。
  - **核心技术**：在 Windows 上支持通过 `WH_KEYBOARD_LL` 用户态钩子，或通过 Interception 驱动。支持极其复杂的 Layer（层，即多模式）、Tap-Hold（点按/长按）、自定义宏。
  - **借鉴意义**：它的配置解析逻辑、状态机实现（Layer 切换）是目前业界最高水平，非常适合作为重构的架构参考。
- **[win-vind](https://github.com/pit-ray/win-vind) (C++)**:
  - **简介**：专为 Windows 设计的系统级 Vim 键位映射工具。
  - **核心技术**：使用原生 C++ 和 Windows API。区分了 GUI 模式和 Editor 模式。
  - **借鉴意义**：它是“系统级 Vim 键位”实现最完整的项目，深入学习它可以了解它是如何解决 `SetWindowsHookEx` 与 `SendInput` 的死循环冲突问题，以及如何利用 Windows API 模拟各种 Vim 命令。
- **[vim-ahk](https://github.com/RCmd/vim-ahk) (AutoHotkey)**:
  - **简介**：用 AutoHotkey 实现的 Windows 系统级 Vim 模式。
  - **借鉴意义**：展示了如何用最少的代码、最巧妙的“按键宏模拟”来实现 `dw`、`ciw`、`dd`、`yy`、`p` 等文本编辑逻辑。

---

## 三、 技术选型推荐 (Technology Stack Selection)

针对你的重构需求，我们提供两种选型路径：

### 推荐路径 A：基于 Rust 重构（面向未来，极致性能与 Copilot 体验）

这是目前最现代、最适合做系统级工具的路径。

```mermaid
graph TD
    A[用户输入 Keyboard/Mouse] -->|SetWindowsHookEx| B[Rust 键盘监听引擎]
    B --> C{当前模式?}
    C -->|Normal Mode| D[拦截输入] --> E[Vim 状态机匹配]
    C -->|Insert Mode| F[透传输入] --> G[Copilot 监听缓冲区]
    E -->|匹配指令| H[OS 快捷键/鼠标模拟 SendInput]
    G -->|触发 AI 补全| I[调用本地/云端 LLM]
    I -->|生成文本| J[轻量级 Win32 建议浮窗]
    J -->|按下 Tab| H
```

#### 1. 核心技术栈
- **语言**：**Rust**。
  - **原因**：零运行时开销，保证击键延迟达到微秒级；无 GC，绝不会卡顿；单二进制部署极为轻量（仅几 MB）；拥有顶级的 AI 库支持（如本地运行 `llama.cpp` 或通过 `reqwest` 异步请求大模型）。
- **按键拦截与注入**：直接使用 **`windows-sys`** 包裹 Win32 API。
  - 使用 `SetWindowsHookEx(WH_KEYBOARD_LL)` 拦截。
  - 使用 `SendInput` 模拟按键与鼠标。
- **多窗口/Caret 追踪**：
  - 使用 `GetGUIThreadInfo` 和 Windows Accessibility (UI Automation) 获取当前活动窗口及光标的绝对坐标，用于定位 Copilot 浮窗。
- **UI 渲染 (Overlay/Hint)**：
  - 使用 **`egui`** 或 **`iced`**（Rust 的高性能轻量级 GUI 库），或者直接利用 Rust 调用原生 Win32 GDI 创建无边框置顶窗口（类似 `mousemaster` 当前的 Hint 渲染）。

#### 2. 为什么这是最佳选型？
- **内存安全与高性能**：键盘监听是极度敏感且高频的任务，Rust 能保证在高频击键下 CPU 占用极低，内存占用在 10MB 左右。
- **Copilot 完美契合**：Rust 可以轻松通过多线程/异步（Tokio）处理 LLM 接口请求，避免网络延迟阻塞键盘监听主线程。

---

### 兼容路径 B：保持 Java (JNA) 架构（小步快跑，复用既有代码）

如果你不希望重新编写 `mousemaster` 中已经实现好的鼠标移动算法、Grid 渲染、Hint 渲染等核心逻辑，可以继续保留 Java 架构。

#### 1. 核心技术栈
- **语言**：**Java 21**。
- **编译器**：**GraalVM Native Image**（当前 `mousemaster` 已采用，打包成无 JVM 依赖 of native 应用程序）。
- **底层库**：**JNA (Java Native Access)**。
- **多模式设计**：
  - 重构当前的 `WindowsKeyboardHook`，引入一个 `ModeManager`。
  - 在 JNA 钩子回调中，根据 `ModeManager.currentMode()` 决定返回 `0`（透传）还是 `1`（拦截）。
  - 使用 `User32.INSTANCE.SendInput` 进行按键注入。

#### 2. 为什么选择此路径？
- **开发效率高**：`mousemaster` 的配置解析器、复杂的数学移动公式、多显示器支持已经非常成熟，继续使用 Java 可以直接在现有代码上进行重构。
- **风险低**：通过重构现有的模式切换逻辑即可实现，无需从零写起。

---

## 四、 核心功能设计方案

### 1. Vim 状态机设计 (Vim State Machine)
无论选择 Rust 还是 Java，映射底层的核心是一个**有限状态机 (FSM)**。

- **输入队列**：维护一个时间窗口内的输入队列（例如 `[d, w]` 或 `[3, d, d]`）。
- **按键映射树 (Trie 树)**：
  ```
  Root
   ├── d (等待下一个键)
   │    ├── w  => 触发 DeleteWord 指令
   │    └── d  => 触发 DeleteLine 指令
   ├── y (等待下一个键)
   │    ├── y  => 触发 CopyLine 指令
   │    └── w  => 触发 CopyWord 指令
   └── [0-9] (倍数输入) => 转换到 Multiplier 状态
  ```
- **超时机制**：如果在 Normal 模式下按下了前缀键（如 `d`），但 1 秒内无后续输入，状态机自动复位，清除缓冲区。

### 2. Insert 模式下的 Vim 模拟实现
为了在系统所有输入框中都支持 Vim 编辑，我们可以采用“**按键宏翻译**”方式。

以下是常用指令的翻译映射表：

| Vim 指令 | 目标动作 | 模拟的按键序列 (SendInput) |
| :--- | :--- | :--- |
| **`h`** | 光标向左 | `LeftArrow` |
| **`l`** | 光标向右 | `RightArrow` |
| **`k`** | 光标向上 | `UpArrow` |
| **`j`** | 光标向下 | `DownArrow` |
| **`w`** | 光标向后移动一个词 | `Ctrl + RightArrow` |
| **`b`** | 光标向前移动一个词 | `Ctrl + LeftArrow` |
| **`0`** | 移动到行首 | `Home` |
| **`$`** | 移动到行尾 | `End` |
| **`dw`** | 删除当前词 | `Ctrl + Shift + RightArrow` $\rightarrow$ `Backspace` |
| **`db`** | 向前删除词 | `Ctrl + Shift + LeftArrow` $\rightarrow$ `Backspace` |
| **`dd`** | 删除整行 | `End` $\rightarrow$ `Shift + Home` $\rightarrow$ `Backspace` |
| **`yy`** | 复制整行 | `End` $\rightarrow$ `Shift + Home` $\rightarrow$ `Ctrl + C` |
| **`p`** | 粘贴 | `Ctrl + V` |

> [!TIP]
> **关于剪贴板的副作用**：模拟 `yy` 会修改系统的剪贴板。如果不希望破坏用户原本的剪贴板，可以在执行模拟前备份剪贴板内容，执行 `Ctrl+C` 获取文本后，再将备份内容恢复回去。

---

## 五、 系统级 Copilot 落地规划

要基于这个键盘底层实现系统级 Copilot，可以分为三个阶段演进：

1. **第一阶段：上下文收集器 (Context Collector)**
   - 在 **Insert 模式** 下，虽然按键被透传给系统，但我们的 Hook 依然会静默记录击键历史，并在内存中维护一个最近输入的字符串缓冲区（如最近 200 个字）。
   - 同时过滤掉退格键、删除键，以保证缓冲区文本与屏幕上显示的文本一致。

2. **第二阶段：光标感知与浮窗显示 (Caret-Aware Overlay)**
   - 通过 `GetGUIThreadInfo` 轮询或在击键时获取当前的 Caret 坐标。
   - 当检测到触发词（如连续两次空格，或 `Ctrl+Space`）时，启动异步任务调用 AI 接口。
   - 在 Caret 坐标下方弹出一个轻量级的透明置顶窗口，渲染 AI 的补全预览。

3. **第三阶段：按键注入与文本替换 (Text Injection)**
   - 用户按下 `Tab`：接受 AI 补全。程序通过 `SendInput` 将 AI 补全的文本模拟输入进去。
   - 用户按下其他任意键：拒绝补全。浮窗立刻消失，输入的按键正常透传。

---

## 附：关于“是否直接基于 Kanata 进行二次开发”的深度评估

如果选择利用 **Kanata**，有两种完全不同的开发思路：**思路 A（直接修改 Kanata 源码）** 和 **思路 B（将 Kanata 用作底层后台服务，通过 TCP API 进行外挂开发/Sidecar 架构）**。

### 1. 两类方案对比

| 评估维度 | 思路 A：直接分叉（Fork）修改 Kanata 源码 | 思路 B（推荐）：Kanata 作为底层 + 自研独立 Sidecar |
| :--- | :--- | :--- |
| **开发方式** | 在 Kanata 源码中添加 GUI 渲染（Overlay）和 LLM 调用。 | 保持 Kanata 不变，通过其暴露的 **TCP Port (-p)** 进行通信。 |
| **开发成本** | **极高**。需要理解 Kanata 复杂的低级键盘事件循环与宏解析源码。 | **低**。只需用你擅长的语言（Rust/Java/Python）写一个控制端。 |
| **UI/大模型集成** | **困难**。Kanata 没有 GUI 和网络通信基础，强行引入 UI 库（如 egui）和异步 LLM 会拖慢整个键盘钩子线程。 | **极易**。Sidecar 拥有完全独立的 GUI 框架和异步网络请求环境。 |
| **可靠性与健壮性** | **差**。如果在 Kanata 主线程中调用 AI 或渲染 UI 发生卡顿，会导致系统级的键盘彻底失去响应。 | **极佳**。即便外挂 UI/AI 程序崩溃，Kanata 依然能保证正常的按键映射不卡死。 |
| **版本同步与升级** | **痛苦**。Kanata 社区活跃，一旦直接改源码，未来合并 upstream 的 Bugfix 和驱动更新将极其困难。 | **完美**。无痛跟随官方升级 Kanata 底层。 |

### 2. 底层通信原理（思路 B）
Kanata 启动时可以通过 `-p <Port>` 启动一个 TCP 监控服务端，例如：
`kanata -c config.kbd -p 10000`

此时你的自研程序（Sidecar）可以通过连接 `localhost:10000`：
1. **获取按键历史 & 模式状态**：Kanata 会将当前的层级切换（例如切到 Normal / Insert 模式）和键入事件以 JSON 形式通过 TCP 广播出来。
2. **触发模式切换**：Sidecar 可以向 TCP 端口发送控制 JSON，强制让 Kanata 切换到特定 Layer（如在用鼠标选取完 UI 目标后切回 Normal 模式）。

### 建议结论
**不要直接修改 Kanata 源码。** 
最佳路径是：使用 **“Kanata（负责零延迟的低层按键拦截、宏映射、多模式切换）” + “自研 Sidecar 进程（负责 UI 绘制、窗口追踪、AI 调用、文本填充）”** 的**双进程外挂（Sidecar）架构**。这能让你用最少的精力，获得最稳固的系统级 Copilot 体验。

---

## 七、 结合方案：Kanata + mousemaster 强强联合架构设计

如果直接将 **Kanata** 与 **mousemaster** 结合，这会是一个**非常互补且完美的架构方案**。它们各自的强项正好填补了对方的弱项。

### 1. 优势互补分析

| 功能模块 | Kanata 的强项 | mousemaster 的强项 | 结合后的职责分配 |
| :--- | :--- | :--- | :--- |
| **物理键盘拦截与钩子** | **极强 (Rust)**。零延迟，能通过驱动级或 WH_KEYBOARD_LL 完美拦截所有按键。 | 较弱。JNA 编写的钩子在高频打字时可能受 JVM GC 抖动影响。 | **Kanata 负责**：系统级按键拦截与多模式切换中心。 |
| **键盘高级特性 (层/宏)** | **极强**。原生支持 Tap-Hold（点按与长按不同功能）、Tap-Dance、自定义宏。 | 较弱。需要自行在 Java 中编写复杂的宏和组合键超时判定逻辑。 | **Kanata 负责**：处理 Vim 的多层模式（Normal/Insert）、多键映射。 |
| **鼠标模拟与物理加速度** | 较弱。仅支持最基本的键盘模拟鼠标，无复杂的惯性与物理加速度曲线。 | **极强**。拥有非常细腻的鼠标移动物理引擎（初速度、加速度曲线、快/慢修饰键）。 | **mousemaster 负责**：执行具体的鼠标移动与点击模拟。 |
| **界面绘制 (Overlay UI)** | **无**。Kanata 是纯无界面的后台守护进程。 | **极强**。拥有成熟的 Grid 模式网格线绘制、Hint 模式字母遮罩标签渲染、多显示器支持。 | **mousemaster 负责**：显示 Hint 覆盖层、Grid 网格线等所有图形界面。 |
| **系统上下文与 AI** | 无相关支持。 | 拥有 Active Window 追踪功能。未来可在此之上集成 Copilot。 | **mousemaster 负责**：运行 Copilot，获取输入缓冲区，渲染建议浮窗。 |

### 2. 双进程协同工作流设计

在这套联合架构下，Kanata 充当**键盘大脑（Keyboard Broker）**，而 mousemaster 充当**执行器与 UI 渲染器（Executor & Renderer）**。

```mermaid
sequenceDiagram
    autonumber
    actor User as 用户
    participant K as Kanata (Rust)
    participant M as mousemaster (Java)
    
    User->>K: 键盘按下 'f' (触发 Hint Mode)
    Note over K: 状态切换至 hint-layer
    K->>M: 通过 TCP 发送 JSON: {"action": "enable_hints"}
    Note over M: UIA 获取界面元素<br/>绘制 Hint 字母标签
    M->>K: 注册临时的高优先级 Keyboard Hook (或接收 K 转发的击键)
    User->>M: 输入 Hint 字母 (例如 'as')
    Note over M: 命中目标坐标，执行点击
    M->>M: 销毁 Hint 界面
    M->>K: 通过 TCP 发送 JSON: {"action": "switch_layer", "target": "normal"}
    Note over K: 恢复为 Normal 模式
```

#### 实现方式 1：基于 TCP 接口实时通信（最优雅）
- **mousemaster** 启动时作为一个后台 TCP Client，连接到 Kanata 的 TCP 服务端。
- Kanata 捕捉到特定指令组合时（例如进入 Grid 模式），向 TCP 广播事件，mousemaster 收到后立即在屏幕上绘图。
- 当 mousemaster 完成交互（如定位完成并模拟了点击），再通过 TCP 控制 Kanata 还原为 Normal 或 Insert 模式。

#### 实现方式 2：基于键盘事件劫持链（最简单，免开发 IPC）
- Windows 系统的低级键盘钩子（`WH_KEYBOARD_LL`）是链式调用的。**后注册的钩子拥有更高的优先级，会先收到按键事件**。
- **正常状态**：只有 Kanata 在运行钩子，拦截普通键入并执行 Normal 模式命令。
- **进入 Hint/Grid 状态**：
  1. 用户在 Kanata 模式下按下快捷键，Kanata 执行 `(cmd "mousemaster --trigger-hint")`。
  2. mousemaster 进程被唤醒，**临时注册**它自己的键盘钩子（此时 mousemaster 的钩子处于链的最前端，优先级高于 Kanata）。
  3. 用户输入的字母先进入 mousemaster，用于定位和确认 Hint，并且被 mousemaster 拦截（吃掉）。
  4. 鼠标定位点击完成后，mousemaster **注销自己的临时键盘钩子**，控制权自动滑回底层的 Kanata。
  - **优点**：不需要编写复杂的 TCP 套接字通信代码，充分利用了 Windows 钩子链的天然特性！

### 3. 架构结论
**Kanata 与 mousemaster 结合是非常完美的方案**。这让你既能享estate 底层键位控制的极致稳定和高性能（Kanata），又能直接继承并复用 mousemaster 成熟的鼠标移动物理引擎和精美的屏幕 Overlay GDI 界面。

---

## 八、 全新终极方案：打造基于 Kanata Rust 库的统一新品 (Unified Rust Rebirth)

这是一个**极具想象力和商业/开源价值**的终极方案：**不把 Kanata 当做独立软件运行，而是将其作为底层 Rust 包（Crate）引入你的新 Rust 工程，并将 mousemaster 的鼠标移动物理与 UI 逻辑移植到 Rust，合成一个统一的系统级输入增强新品。**

### 1. 开源协议完美兼容 (GPL-3.0)
- **Kanata** 使用 **GPL-3.0** 开源协议。
- **mousemaster** 同样使用 **GPL-3.0** 开源协议。
- **结论**：将两者代码整合为一个统一的 Rust 新项目完全符合开源合规性（编译后的新产品继续以 GPL-3.0 开源即可）。

### 2. 统一新品的系统架构设计

在全新的 Rust 工程中，我们可以将 Kanata 视为**键盘驱动/事件流引擎**：

```
+-------------------------------------------------------------+
|               Unified Rust Product (新产品进程)             |
|                                                             |
|  +---------------------+           +---------------------+  |
|  |     UI 渲染线程     |           |   大模型协处理器    |  |
|  | (egui / transparent)|           |  (Tokio / Copilot)  |  |
|  +----------^----------+           +----------^----------+  |
|             |                                 |             |
|             | 内存通道 (Channels)             |             |
|             |                                 |             |
|  +----------v---------------------------------v----------+  |
|  |                 核心调度器 (Event Loop)                |  |
|  +----------------------------^--------------------------+  |
|                               |                             |
|                               | 击键事件流                  |
|                               |                             |
|  +----------------------------v--------------------------+  |
|  |        Kanata 键盘状态机子系统 (Rust Crate / Submodule) |  |
|  |     [ 监听物理键盘 Hook -> 解析模式 Layer -> 拦截与过滤 ]  |
|  +-------------------------------------------------------+  |
+-------------------------------------------------------------+
```

### 3. 如何在代码层面将 Kanata 依赖引入

Kanata 的仓库结构是模块化的，你可以将它作为 **Cargo Workspace** 的成员引入，或者直接作为 Git 依赖写进你新工程的 `Cargo.toml` 中：

```toml
[dependencies]
# 引入 Kanata 内部的状态机核心和解析引擎（或使用 git submodule 指向 Kanata 目录）
kanata-keyberon = { git = "https://github.com/jtroo/kanata.git" }
kanata-parser = { git = "https://github.com/jtroo/kanata.git" }
# 或者直接依赖核心逻辑包进行包装
```

在大脑的主循环（Main Event Loop）中：
- 启动 Kanata 子模块的钩子线程。
- 注册一个回调通道（Channel），当 Kanata 发生 Layer 切换（如切到 Normal、Hint）或捕获到字符时，数据不通过 TCP，而是直接通过**内存管道（如 `crossbeam-channel`）**毫秒级推送到主进程。

### 4. 移植 mousemaster 的关键工作

1. **鼠标物理引擎移植**：将 mousemaster 的 Java 移动算法（带有物理速度加速曲线的坐标更新逻辑）用 Rust 实现。在 Rust 中使用 `std::time::Instant` 可以获得更高精度的微秒级更新，鼠标轨迹会比 Java 版更顺滑。
2. **绘制 GDI / Direct2D 遮罩界面**：在 Rust 中使用轻量级 UI 框架（如 `egui`），通过 Windows API (`SetWindowLongPtrW`) 将窗口设为**无边框、鼠标点击穿透、完全置顶透明窗**，用于绘制 Hint 字母和 Grid 网格线。
3. **AI 大模型接入**：利用 Rust 的 `tokio` 异步框架，非阻塞地请求外部大模型接口（或者使用 `ort` Crate 直接在本地 CPU/GPU 上运行 ONNX 量化模型），生成补全文本。

### 5. 方案总结
- **优势**：**无与伦比的性能与便携性**。新产品为单一 EXE，大小控制在 10MB 以内，内存占用极低（<15MB）。消除了多进程 TCP 通信的安全隐患与额外延迟，用户体验极其丝滑。
- **定位**：这不仅仅是重构 mousemaster，而是创造了一个**系统级 Vim 操作与 AI Copilot 完美融合的全新硬核开源产品**，在 GitHub 上具有极高的明星潜力。

---

## 九、 核心架构分层设计：Rust 与 mousemaster 的职责边界

如果引入 Rust 开发，由于 Rust 和当前的 Java 版 `mousemaster` 都具备“拦截按键”和“键位映射”的能力，为避免两个钩子冲突（如按键重复拦截、按键死锁或双重映射），必须进行严格的**分层与职责划分**。

我们分两种情况来讨论职责分层：

### 1. 混合双进程方案下的分层（Rust 键盘大脑 + Java 视觉执行器）

如果选择让两个进程协同工作，必须采用**“单一真理源”（Single Source of Truth）**原则：**由 Rust 统一接管所有日常键盘输入，Java 版 mousemaster 退化为“被动执行的视觉与鼠标外挂”**。

```
+------------------------------------------------------------+
|                       用户物理击键输入                     |
+------------------------------+-----------------------------+
                               |
                               v
+------------------------------------------------------------+
|            层 1：键盘事件流拦截（Rust 主钩子线程）          |
|            - 负责注册系统唯一的全局 WH_KEYBOARD_LL 钩子      |
+------------------------------+-----------------------------+
                               |
                               v
+------------------------------------------------------------+
|            层 2：模式状态机与映射逻辑（Rust 核心层）        |
|            - 判定当前是 Insert 还是 Normal 模式            |
|            - 匹配自定义键盘映射（前缀键 Trie 树）           |
+------------------------------+-----------------------------+
                               |
                               |  根据模式与指令
                               |  分发不同的动作事件
                               |
            +------------------+------------------+
            |（非鼠标/UI 动作）                   |（鼠标移动/绘制 UI 动作）
            v                                     v
+-----------------------+             +-----------------------+
|  层 3a：系统宏执行    |             |  层 3b：IPC 协议发送   |
|  - 发送删除、复制、    |             |  - 通过 TCP / 共享内存 |
|    粘贴等键盘快捷键宏  |             |    发送动作和坐标指令 |
+-----------------------+             +-----------+-----------+
                                                  |
                                                  v
                                      +-----------------------+
                                      | 层 4：物理移动与 UI   |
                                      | （Java mousemaster）   |
                                      | - 运行平滑鼠标物理公式|
                                      | - 渲染 Hint/Grid 界面  |
                                      +-----------------------+
```

- **键盘映射权归 Rust**：
  - `mousemaster.properties` 中的键盘热键映射部分全部作废，统一由 Rust 的映射配置文件（或 Kanata 的 `.kbd` 文件）管理。
  - Rust 负责监听所有的按键序列。当匹配到移动指令（如 `i`, `j`, `k`, `l`）或 UI 触发键（如 `f`, `g`）时，拦截物理按键，转而向 Java 端发送“移动指令/绘图指令”。
- **UI 与鼠标模拟权归 Java**：
  - Java 端的 `mousemaster` 启动时不注册全局键盘钩子，不拦截任何普通键盘按键。
  - 它只提供一个 TCP 服务端，接收类似 `{"command": "move_mouse", "dx": 0, "dy": -10}` 或 `{"command": "show_grid"}` 的指令，然后调用它的物理加速度引擎移动鼠标，或者绘制网格线。
  - **特例（Hint 字母输入）**：当进入 Hint 模式时，为了实现绝对零延迟，Java 端可以临时注册一个高优先级的键盘钩子拦截输入，一旦定位点击完成就立刻销毁这个临时钩子，将控制权还给 Rust。

---

### 2. 纯 Rust 单进程方案下的分层（终极重写方案）

如果是直接基于 Rust 将整个产品重写，那么分层将完全属于**项目内部的代码架构分层**，设计非常清晰：

```
+-----------------------------------------------------------------+
|                       新产品内部模块分层                        |
|                                                                 |
|  +-----------------------------------------------------------+  |
|  | 层 5：AI 协处理器 (tokio 异步服务)                          |  |
|  | - 维护输入文字上下文缓存、非阻塞请求 LLM API                 |  |
|  +-----------------------------^-----------------------------+  |
|                                | 触发/取消补全                  |
|  +-----------------------------v-----------------------------+  |
|  | 层 4：UI 表现层 (egui / transparent overlay window)         |  |
|  | - 绘制 Hint 字符、Grid 辅助线、Copilot 联想浮窗               |  |
|  +-----------------------------^-----------------------------+  |
|                                | 绘制坐标/文字更新              |
|  +-----------------------------v-----------------------------+  |
|  | 层 3：动作执行器 (Action Executor)                         |  |
|  | - 模拟鼠标点击、平滑曲线移动算法、键盘快捷键宏注入 (SendInput) |  |
|  +-----------------------------^-----------------------------+  |
|                                | 动作分发 (例如 MoveUp, Click)  |
|  +-----------------------------v-----------------------------+  |
|  | 层 2：状态机解析引擎 (Remap Engine / Kanata Crate)          |  |
|  | - 管理 Normal / Insert / Layer 状态，解析按缀 Trie 树       |  |
|  +-----------------------------^-----------------------------+  |
|                                | 拦截并提取击键事件            |
|  +-----------------------------v-----------------------------+  |
|  | 层 1：系统钩子驱动 (WH_KEYBOARD_LL Hook)                    |  |
|  | - windows-sys 低级 API 包装，最先捕获物理输入                |  |
|  +-----------------------------------------------------------+  |
+-----------------------------------------------------------------+
```

### 3. 架构建议
如果希望规避“两个按键映射引擎打架”的问题，**纯 Rust 的单进程内部模块分层是最简单、运行效率最高的方案**。

如果依然想保留 Java 版 mousemaster 的现有代码进行过渡，就必须剥离 Java 端的“全局键盘重映射与拦截（WH_KEYBOARD_LL）”，仅保留其“物理鼠标运动线程”和“窗口 Overlay 绘制线程”，并通过 TCP 或本地进程通道接受 Rust 核心的指令调用。

---

## 六、 总结与下一步行动建议

1. **如果你想打造一款具备明星开源潜力的全新产品（极力推荐）**：
   - 走 **路径三（全新 Rust 统一产品方案）**。以 Kanata 作为键盘子系统依赖，用 Rust 重写 mousemaster 的鼠标算法和 UI 界面，融合成一个高性能的单进程超级输入助手。
2. **如果你目前希望以最快、最低成本看到效果**：
   - 走 **结合方案（双进程外挂架构）**。保持现有的 Java 版 `mousemaster`，仅通过临时键盘钩子（Hook 抢占链）或 TCP 通信，做成 Kanata 的“图形端外挂”。
3. **如果你暂时不想引入 Rust 开发**：
   - 继续在当前 Java (`mousemaster`) 架构上通过 JNA 重写键盘逻辑，但需要自己处理复杂的状态机映射，且难以利用 Kanata 的 Tap-Hold 等高级键盘特性。
