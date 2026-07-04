# Mousemaster Vim-style 桌面与标签页效率控制套件

本工程是一个基于 **Mousemaster** (键盘鼠标模拟器) 与 **Rust 守护进程 (Windows 虚拟桌面管理)** 深度融合的高效系统控制套件。

通过在 `normal-mode` 下引入符合 Vim 哲学的前缀模式（Prefix Mode），结合底层 Rust 桌面接管，实现了键盘对 Windows 11 虚拟桌面和常用标签页系统的极致、无感、流畅控制。

---

## 🎨 核心设计与视觉反馈

为了提供最直观的操作状态反馈，本套件充分利用了 Mousemaster 悬浮指示器的**边框（Outline）变色**机制：

*   🔴 **`normal-mode` (红色悬浮球)**：常规控制状态，可用于模拟鼠标移动、滚动、点击等。
*   🟣 **`workspace-prefix-mode` (紫色边框 - `#800080`)**：按下 **`w`** 后触发。此时进入虚拟桌面控制前缀状态。
*   🔵 **`tab-prefix-mode` (青色边框 - `#00FFFF`)**：按下 **`t`** 后触发。此时进入标签页/窗口控制前缀状态。

> [!NOTE]
> 前缀模式带有 **1.5秒无输入超时自动退回红色常规模式** 的安全设计。输入任何无效按键也会立即重置回 `normal-mode`，保证日常键入和盲操的连贯性，绝不卡死。

---

## ⌨️ 快捷键速查表 (Vim 风格)

按下 `Caps Lock`（或 `Alt + Caps Lock`）进入红色 `normal-mode` 后，可以使用以下指令集：

### 🖥️ 1. 虚拟工作区控制 (先按 `w`，边框变🟣)

| 组合键 | 动作名称 | 映射键鼠 / 系统 API 行为 |
| :--- | :--- | :--- |
| **`w` ➔ `1` ~ `9`** | 直达指定桌面 | 触发隐藏通道键，由 Rust 守护进程调用 `switch_desktop` 瞬移跳转 |
| **`w` ➔ `n`** | 新建虚拟桌面 | 模拟发送 `Ctrl + Win + D` 并滑过 |
| **`w` ➔ `d`** | 关闭当前桌面 | 模拟发送 `Ctrl + Win + F4` |
| **`w` ➔ `[`** | 上一个桌面 | 模拟发送 `Ctrl + Win + ←` |
| **`w` ➔ `]`** | 下一个桌面 | 模拟发送 `Ctrl + Win + →` |

### 📄 2. 标签页与窗口管理 (先按 `t`，边框变🔵)

| 组合键 | 动作名称 | 映射行为 |
| :--- | :--- | :--- |
| **`t` ➔ `n`** | 新建标签页 | 模拟发送 `Ctrl + T` (支持浏览器/开发IDE等) |
| **`t` ➔ `d`** | 关闭当前标签页 | 模拟发送 `Ctrl + W` |
| **`t` ➔ `[`** | 切换到左侧标签页 | 模拟发送 `Ctrl + Shift + Tab` |
| **`t` ➔ `]`** | 切换到右侧标签页 | 模拟发送 `Ctrl + Tab` |

### 🖱️ 3. 常规控制与重新映射 (在 `normal-mode` 直接按)

*   **光标移动**：`i` (上)、`k` (下)、`j` (左)、`l` (右)
*   **鼠标左击**：`u` (点击) / `v` (锁定/解除锁定左键按下，即拖拽/选择文本)
*   **鼠标右击**：`o`
*   **滚轮滑动**：`m` (向上滚动)、`n` (向下滚动)
*   **页面直达**：`gg` (页面最顶端) / `Shift + G` (页面最底端)
*   **系统导航**：`Shift + H` (后退) / `Shift + L` (前进)
*   **行控制剪切**：`dd` (剪切当前行文本)
*   **剪贴板**：`y` (复制) / `p` (粘贴)

---

## 🛠️ 架构设计与解耦原理

本系统采用**虚拟通道（Virtual Channel）去耦合架构**：

```mermaid
graph TD
    A[用户按键: w + 1] --> B[Mousemaster normal-mode]
    B -->|识别前缀| C[切换为 workspace-prefix-mode 紫色悬浮球]
    C -->|按下 1| D[触发虚拟通道键 Alt+Ctrl+Shift+Win+1]
    D --> E[Windows OS 热键底层拦截]
    E --> F[Rust 守护进程: mousemaster-daemon]
    F -->|调用 WinVD Windows API| G[切换至虚拟桌面 1]
    G --> H[自动退回 normal-mode 红色悬浮球]
```

1.  **Mousemaster 职责**：负责所有前缀模式的状态转换、悬浮指示器的颜色重绘以及按键事件 of 重写。
2.  **隐藏热键通道**：Mousemaster 将 `w` + `1` ~ `9` 的输入，转换为普通应用程序绝不会占用的系统级隐藏热键组合：`Ctrl + Shift + Alt + Win + [1-9]`。
3.  **Rust 守护进程职责**：在后台无感监听该热键通道。当捕获到该热键时，通过底层 Win32 COM 接口（封装于 `winvd` 库中）执行 `switch_desktop(idx)`，完美绕过了 Windows 对跨虚拟桌面操作的严格限制。

---

## 🚀 编译与安装运行

### 1. 编译 Rust 守护进程
在控制台中使用 Nushell 编译守护进程：
```nushell
cargo build --release
```
编译生成的程序位于 `.\target\release\mousemaster-daemon.exe`。

### 2. 部署配置文件
1. 将本仓库中的 [mousemaster.properties](file:///D:/Workspace/Apps/Manual/mousemaster/mousemaster.properties) 放置于您本地的 `mousemaster.exe` 所在的同级目录下。
2. 保存后，`mousemaster.exe` 会自动实时热重载（不需要重启程序）。

### 3. 运行服务
您可以将 `mousemaster-daemon.exe` 以及 `mousemaster.exe` 加入 Windows 的开机自启任务中，或手动在后台运行：
```nushell
$env.RUST_LOG = "info"
.\target\release\mousemaster-daemon.exe
```
确保守护进程持续在后台驻留运行。
