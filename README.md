# MiniTranslation

Windows 托盘翻译工具，使用 Rust、Win32 和系统自带的 WinHTTP。双击 Ctrl 唤出输入框，按 Enter 翻译，按 Ctrl + Enter 复制译文。

**翻译需要联网。** 默认服务 MyMemory 免密钥，词库由服务商在线维护。程序没有内置离线词典。

## 开始使用

1. 将 `dist\MiniTranslation.exe` 放到固定目录，双击运行。只有源码时，先按[构建与测试](#构建与测试)生成程序。
2. 输入 `Hello world`，按 Enter 翻译。Shift + Enter 可换行。收到结果后，点击复制按钮或按 Ctrl + Enter。
3. 按 Esc 或点击窗口外部即可隐藏翻译框。下次双击 Ctrl 或单击托盘图标即可打开。
4. 点输入框右侧的齿轮或按 `Ctrl + ,` 打开设置。「常规」中可以选择翻译服务、目标语言和颜色主题。薄荷、海蓝、浅紫、夜色四种主题均可预览，点击「保存」保留选择。

可在设置中或右键托盘图标切换「开机自启动」。它默认关闭，开启后在当前 Windows 用户登录时静默运行。移动程序后请在新位置重新开启。要彻底退出程序，在翻译窗口按 Ctrl + Q，或右键托盘图标选择「退出」。

## 自定义唤起快捷键

在「设置 → 常规」中点击「唤起快捷键」旁的按键，直接按下想用的键，再点「保存」。录入时按 Esc 可取消。

- **双击单键**。录入时按一次 A，之后快速按两次 A 唤起。T、Ctrl 等单键用法相同。字母仍会输入到原应用，建议避开常用字母。翻译框内输入重复字母不会触发唤起。
- **组合键**。如果 Listary 也用双击 Ctrl，可以录入 Ctrl + Alt + T。保存时若提示组合键冲突，请换一组。

## 划词翻译

**默认关闭。** 在「设置 → 常规」中开启「划词翻译」并保存。选中其他应用中的文字后，按 Ctrl + Alt + D 即可翻译。该组合键也可自定义。

只有按下划词快捷键时，程序才通过 Windows UI Automation 读取选区，并将选中文字发给当前翻译服务。划词时不读写剪贴板，不解析关键词。例如选中 `yd hello` 会翻译整段文字，不会打开网页。

密码框不支持划词。部分应用不向 Windows 提供选区内容，此时请手动复制并粘贴到翻译框。

## 关键词

用法参考 [Listary 的网络搜索](https://help.listary.com/zh-Hans/web-search)。关键词区分大小写，后面要加空格。可以组合一个服务名和一个目标语言或语言对，临时覆盖默认设置。

| 输入 | 按 Enter 后 |
| --- | --- |
| `你好` | 智能互译模式下译成英语 |
| `jp 早上好` | 译成日语，`jp` 是 `ja` 的别名 |
| `fr>zh bonjour` | 明确指定法语译中文 |
| `dl en 明天见` | 使用已配置的 DeepL 译成英语 |
| `youdao hello` | 使用已配置的有道智云，结果显示在窗口内 |
| `yd hello` | 用浏览器打开有道词典，其他网页关键词有 `g` 谷歌翻译、`b` 百度翻译、`wiki` 中文维基百科 |
| `\it works` | 翻译原文 `it works`，避免将开头的 `it` 识别为意大利语命令 |

智能互译把中文译成英语，其他语言译成中文。程序按汉字、假名、韩文和西里尔字母推测语种，其余默认英语。纯汉字日文、法语等容易误判，建议直接写语言对。

支持 `zh` 中文、`en` 英语、`ja` 日语、`ko` 韩语、`fr` 法语、`de` 德语、`es` 西班牙语、`ru` 俄语、`it` 意大利语和 `pt` 葡萄牙语。

在「设置 → 关键词」中每行填写一条规则。等号右侧可填语言代码、语言对、服务名或 HTTPS 地址。网址中放一个 `{q}`，程序会自动编码查询内容。

```text
英 = en
日中 = ja>zh
ms = microsoft
bing = https://www.bing.com/search?q={q}
```

## 翻译服务

在「设置 → 常规」中选择默认服务，按需填写密钥并保存。清空密钥并保存即可移除对应凭据。各家支持的语言、额度和费用以服务商为准。

MyMemory 的首选译文有时会偏离语境。如果该次响应里还有同一句原文的其他译法，窗口会显示「候选译文」菜单。选中后可直接复制，不会重新发送原文。

| 服务与官方文档 | 关键词 | 密钥栏 |
| --- | --- | --- |
| [MyMemory](https://mymemory.translated.net/doc/spec.php) | `mymemory` | 免密钥，每次最多 500 个 UTF-8 字节，另有[每日限额](https://mymemory.translated.net/doc/usagelimits.php) |
| [有道智云](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/index.html) | `youdao` | 绑定文本翻译服务的应用 ID 和应用密钥 |
| [DeepL](https://developers.deepl.com/docs/getting-started/auth) | `deepl` 或 `dl` | 完整 API 密钥，Free 密钥保留 `:fx` 后缀 |
| [Google Cloud Translation](https://docs.cloud.google.com/translate/docs/authentication) | `google` | 启用 Basic v2 的项目 API 密钥 |
| [微软 Azure Translator](https://learn.microsoft.com/zh-cn/azure/ai-services/translator/text-translation/reference/authentication) | `microsoft` | 全局单服务资源填密钥，区域或多服务资源还需填写区域 |

两段凭据用半角竖线分隔，中间不加空格。有道填 `应用ID|应用密钥`，微软的区域资源填 `密钥|区域`，例如 `密钥|eastasia`。

## 隐私与权限

- 在翻译框输入时，程序只在本机解析关键词。按 Enter 提交翻译或触发划词翻译后，原文才会发给所选服务商。MyMemory 将文本作为 HTTPS 请求的查询参数。网页查询内容可能出现在浏览器历史记录中，请避免提交敏感信息。
- 双击快捷键使用 Windows 原始输入，只跟踪目标键的状态和计时信息。程序不保存翻译历史。
- 设置保存在 `%LOCALAPPDATA%\MiniTranslation\settings.json`，密钥保存在 Windows 凭据管理器的 `MiniTranslation/服务名` 通用凭据中。请勿把密钥写入关键词。
- 无需管理员权限。自启动使用当前用户的注册表 Run 项。移除程序前先关闭自启动并退出，再删除 exe。需要彻底清理时也可删除上述设置和凭据。

## 构建与测试

在 Windows 上安装 Rust 稳定版 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK，然后在仓库根目录运行以下命令。

```powershell
cargo test --locked
cargo build --locked --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item -LiteralPath .\target\release\MiniTranslation.exe -Destination .\dist\MiniTranslation.exe
.\dist\MiniTranslation.exe
```

默认测试不调用翻译接口。可以单独运行 `cargo test --locked live_mymemory -- --ignored`，它会向 MyMemory 发送 `Hello world`，检查是否返回中文。

[MIT 许可证](LICENSE)
