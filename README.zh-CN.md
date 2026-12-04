<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
  <img alt="TunRay" src="docs/assets/wordmark-light.png" width="300">
</picture>

**极速的 Windows Xray 与 OpenVPN 客户端。毫秒级测试，切换比 v2rayN 快 40 倍。**

基于 Rust 引擎，用你自己的服务器。

[**下载**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[使用指南（英文）](docs/user-guide.md) ·
[故障排查（英文）](docs/troubleshooting.md) ·
[English](README.md) ·
[فارسی](README.fa.md) ·
[Русский](README.ru.md)

<img src="docs/assets/demo.gif" alt="TunRay 测试 20 个本地服务器，列表按延迟排序，然后连接最快的那个并切换到另一个，列表顺序保持不变" width="860">

</div>

> 本页是[英文 README](README.md) 的精简版，两者如有出入，以英文版为准。中文翻译还没有经过母语者审校，欢迎指正。

## 实测速度

TunRay 的引擎用 Rust 编写，会在你点击之前就让 Xray 准备就绪，所以测试、连接和切换都只需几毫秒。测试在同一台 Windows 11 电脑上用 20 个本地服务器进行，排除了网速的影响：

| | TunRay | v2rayN 8.0.2 | Throne 1.4.6 |
|---|---|---|---|
| 测试 20 个服务器 | **81–120 毫秒** | 1,399–2,266 毫秒 | 268–288 毫秒 |
| 切换服务器时的断线时间 | **12–18 毫秒** | 740–778 毫秒 | 216–249 毫秒 |
| 连接到第一个请求成功 | **17–69 毫秒** | 未测 | 254–273 毫秒 |

也就是说，测试比 v2rayN 快 12 到 28 倍，切换时的断线时间短 40 到 65 倍。每个范围来自 TunRay 0.2.6 的 3 到 6 次运行。[测试方法（英文）](docs/benchmark.md)，以及在你自己电脑上重复测试的[脚本](benchmarks/)。

## 与众不同之处

- **规则即时生效，连已打开的页面也一样。** 连接中修改规则，不到十分之一秒就作用于当前连接，无需重连。TunRay 还会重置受影响的连接，已经打开的标签页会立刻走新路线。
- **按应用设置规则。** 让 Telegram 走服务器、让游戏直连，或直接屏蔽某个应用。从正在运行的应用中选择，显示它们自己的图标和名称，也可以浏览任意 `.exe`。
- **Xray 与 OpenVPN 合一。** 把 `.ovpn` 文件和 VLESS、Hysteria2 链接放在一起。在 VPN 模式下 Xray 位于 OpenVPN 之前，所以你的规则和直连网站对 OpenVPN 服务器同样有效。
- **"已保护"意味着已验证。** 只有真实请求通过服务器后，TunRay 才显示已保护。切换时先验证新服务器，切换失败则保持原来的连接。
- **自动恢复。** 睡眠、网络变化或多次检查失败后会自动重连，并在不断开你的情况下换到最快的可用服务器。
- **告诉你哪里出了问题。** 连接失败时，TunRay 会判断是你的网络、局域网还是服务器的问题，并直接告诉你。
- **与其他 VPN 并存时结果依然真实。** 测试通过你的真实网卡发出，只能经由其他 VPN 连通的服务器会被标出。
- **取消和断开即时生效。** 连接中途取消会立刻停止，在所有模式下都一样。
- **带上你的服务器。** 读取同一台电脑上 v2rayN、NekoRay 和 Throne 的服务器与订阅，不改动这些应用。
- **安全设计。** 导入 `.ovpn` 时会移除可能运行程序或读写文件的选项。VPN 服务只接受本机的类型化请求，并自行生成每个 Xray 配置。内置核心按固定哈希校验，更新按 TunRay 自己的签名密钥校验，每个版本都附带签名的构建证明。
- **数据不离开你的电脑。** 无账号、无遥测。它唯一主动发出的请求是在 GitHub 上检查新版本，可以关闭。

## 下载

| 文件 | 用途 |
|---|---|
| `TunRay_<version>_x64-setup.exe` | **安装程序。** 大多数人选这个就行，它会一并安装 VPN 模式需要的服务。 |
| `TunRay_<version>_x64-portable.zip` | 便携版，免安装。「应用」和「整台电脑」模式可以用，VPN 模式和 OpenVPN 需要安装版。 |
| `SHA256SUMS.txt` | 两个文件的校验值，用来核对下载是否完整。 |

也可以用 winget 安装，装的是同一个安装程序：

```powershell
winget install MahanImanian.TunRay
```

系统要求：Windows 10 或 11，64 位。

> 安装程序暂时还没有代码签名，Windows 可能会提示「Windows protected your PC」。点 **More info**，再点 **Run anyway** 即可。请只从本仓库的 [Releases](https://github.com/Mahan-Imanian/tunray/releases) 页面下载 TunRay。

## 快速上手

1. **添加服务器。** 在程序里任意位置按 <kbd>Ctrl</kbd> <kbd>V</kbd>，就能粘贴分享链接、订阅地址或二维码截图。.ovpn 文件可以直接拖进窗口。点「添加服务器」还能从 v2rayN、NekoRay 或手机导入。
2. **测试。** 新加的服务器会自动测试，最快的会排到最前面。
3. **连接。** 双击服务器，或者按 <kbd>Enter</kbd>。
4. **选择谁走这条连接。** **VPN** 覆盖所有程序，**整台电脑** 使用 Windows 系统代理，**应用** 只给你手动指向本地端口的程序用。

## 功能

- 支持 VLESS（REALITY、XHTTP）、VMess、Trojan、Shadowsocks、Hysteria2 和 WireGuard。
- 支持 OpenVPN 的 .ovpn 文件，可以一次拖入多个（仅限 VPN 模式，内置 OpenVPN 2.6.23）。连接所需的时间和 OpenVPN 自身的握手差不多，完全没有响应的服务器约 8 秒后判定失败。配置里会运行程序或读写文件的选项会在导入时移除，TunRay 会列出移除了哪些。
- 可以从分享链接、base64 列表、Clash 或 sing-box 配置、订阅地址和二维码导入。
- 一键导入本机 v2rayN、NekoRay 和 Throne 里的服务器和订阅，不会改动它们。
- 订阅可以手动更新（<kbd>Ctrl</kbd> <kbd>U</kbd>），也可以定时更新。所有线路会同时尝试，订阅地址被封也不会拖慢速度。
- 路由规则，内置中国、伊朗、俄罗斯网站直连预设，以及常见广告和跟踪拦截。
- 规则也可以针对整个应用：从正在运行的应用中选择（显示应用本身的图标和名称），或浏览选择它的 `.exe`。规则对 OpenVPN 服务器同样有效。
- 修改规则后远不到 100 毫秒即作用于当前连接，不会断开。已经打开的网页也会立刻改走新的线路。
- 连接过程中随时可以取消：「连接」按钮会变成「取消」，连接立刻停止。连接或切换时，服务器在列表中的位置保持不变。
- 窗口不在前台时，连接、切换或断开都会弹出 Windows 通知。
- 自动更新：新版本在后台下载并校验签名，点一下就会重启到新版本，并自动重新连接。
- 界面支持简体中文、English、فارسی 和 Русский。

## 帮助与反馈

遇到问题，先看[故障排查](docs/troubleshooting.md)（英文）。报告问题请[提交 issue](https://github.com/Mahan-Imanian/tunray/issues/new/choose)，并附上 **设置 › 帮助 › 保存报告** 生成的诊断报告。报告会去掉服务器名称、地址、ID 和 IP 地址。请不要在 issue 里贴服务器链接或订阅地址。

## 许可证

TunRay 的源代码以 [PolyForm Shield 1.0.0 许可证](LICENSE) 公开。你可以使用它、阅读代码、自己构建和修改，在家或在公司都可以。许可证唯一不允许的，是用 TunRay 的代码去做一款与它竞争的产品，不论免费还是收费，比如换个名字的同款应用。

0.2.4 及更早的版本以 GPL-3.0 发布，这些版本仍然适用 GPL-3.0。
