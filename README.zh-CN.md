<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
  <img alt="TunRay" src="docs/assets/wordmark-light.png" width="300">
</picture>

**一款快速的 Windows Xray 与 OpenVPN 客户端，用你自己的服务器。**

[**下载**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[使用指南（英文）](docs/user-guide.md) ·
[故障排查（英文）](docs/troubleshooting.md) ·
[English](README.md) ·
[فارسی](README.fa.md) ·
[Русский](README.ru.md)

<img src="docs/assets/demo.gif" alt="TunRay 测试 20 个本地服务器，列表按延迟排序，然后连接最快的那个并切换到另一个，列表顺序保持不变" width="860">

</div>

> 本页是[英文 README](README.md) 的精简版，两者如有出入，以英文版为准。中文翻译还没有经过母语者审校，欢迎指正。

## 为什么选 TunRay

- **快，从引擎开始。** 引擎用 Rust 编写，在你点击之前就把 Xray 准备好了。在同一台电脑上，它测试 20 个服务器用时 0.08 到 0.12 秒，v2rayN 8.0.2 需要 1.4 到 2.3 秒，Throne 需要 0.27 到 0.29 秒。切换服务器时只断开 12 到 18 毫秒，v2rayN 约 0.75 秒，Throne 约 0.23 秒。[测试方法（英文）](docs/benchmark.md)
- **国内网站走直连。** 在「活动」里点开任意网站，选「始终直连」，之后它就不再经过代理，看到的是你自己的 IP。网银、政务这类网站通常就需要这样。内置的「中国网站直连」预设会让所有以 .cn 结尾的网站直接访问，在任何模式下都有效，包括 VPN 模式。
- **真实测速。** 每个服务器都会通过 Xray 发一个真实请求来测，而不只是 TCP ping。在你的网络里被封的服务器会直接显示失败。开着别的 VPN 时，测试会走你真实的网卡，结果依然可信。
- **显示「已保护」，才是真的连上了。** 必须有真实请求成功通过服务器，才算连接成功。切换时会先验证新服务器，如果它不通，你会留在原来的服务器上。
- **自己守着连接。** 电脑从睡眠中唤醒、网络发生变化后会自动重连，必要时换到最快的可用服务器。
- **数据只留在你的电脑上。** 没有账号，也没有统计上报。它自己发出的唯一请求是去 GitHub 检查新版本，这个也可以关掉。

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
