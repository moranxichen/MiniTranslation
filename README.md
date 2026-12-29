# MiniTranslation

**简体中文** · [English](README.en.md) · [日本語](README.ja.md)

轻量、免安装的 Windows 托盘翻译工具。双击 <kbd>Ctrl</kbd> 即可输入，按 <kbd>Enter</kbd> 翻译，按 <kbd>Ctrl</kbd> + <kbd>Enter</kbd> 复制译文。

| x64 主程序 | x86 主程序 | 托盘空闲内存 · x64 |
| --- | --- | --- |
| **466 KiB** | **411.5 KiB** | 专用工作集 **约 1.5 MiB**，总工作集 **约 18.5 MiB** |

单个 EXE 即可运行。中英词库单独下载，查词时按需读取，不会将整个词库加载到内存。

<details>
<summary>文件大小和内存占用是怎么测的？</summary>

文件大小取自 [v0.4.0 发布附件](https://github.com/moranxichen/MiniTranslation/releases/tag/v0.4.0)，不含可选词库。内存数据来自一台 Windows 11 x64 电脑，本地构建的 v0.4.0 x64 已在托盘运行约 5 小时，两个方向的词库均已安装。

翻译窗口隐藏、没有翻译请求时，每 5 秒读取一次 Windows 进程性能计数器，持续 60 秒，取 13 次采样的中位数。专用工作集（`WorkingSetPrivate`）只计算进程独占的物理内存。[总工作集](https://learn.microsoft.com/zh-cn/windows/win32/memory/working-set)（`WorkingSet`）还包括可共享的内存页，已包含专用部分。实际占用会随系统环境和使用情况变化。

</details>

**[下载 Windows x64](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x64.exe)** · [下载 Windows x86](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-x86.exe) · [中英离线词库](https://github.com/moranxichen/MiniTranslation/releases/latest/download/MiniTranslation-dictionaries.zip) · [所有版本](https://github.com/moranxichen/MiniTranslation/releases)

![双击 Ctrl 唤起翻译框，输入 rainbow 查本地词典，单击第二条释义复制](assets/demos/quick-translate.gif)

**中英互译优先查本地词典。** 词库独立于 exe，命中时无需联网或配置 API 密钥。没有安装对应词库、未命中或翻译其他语言时，程序会将原文发送到选定的在线服务。默认在线服务 MyMemory 免密钥。

## 开始使用

1. 64 位 Windows 下载 `MiniTranslation-x64.exe`，32 位 Windows 下载 `MiniTranslation-x86.exe`。将其中一份放到固定目录，双击运行。要使用[离线词典](#离线词典)，再将词库包解压到同一目录。
2. 双击 Ctrl 或单击托盘图标唤起翻译框。输入框会自动获得焦点并选中上次的文字，直接打字即可替换。输入 `apple`，按 Enter 查询。Shift + Enter 可换行。
3. 所有释义和候选译文直接列在结果区，较长时可滚动。单击任意一条即可复制这条内容，复制按钮或 Ctrl + Enter 默认复制首条，之后复制上次点选的条目。
4. 按 Esc 或点击窗口外部即可隐藏翻译框。点输入框右侧的齿轮或按 `Ctrl + ,` 打开设置。

## 界面语言与设置

在「设置 → 常规 → 界面语言」中选择简体中文（默认）、English 或日本語。选择后可立即预览，点「保存」后下次启动仍会使用所选语言，点「取消」则恢复原设置。**界面语言不影响翻译方向。**

- 「常规」还可以设置唤起快捷键、开机自启动和划词翻译，并预览薄荷、海蓝、浅紫、夜色四种主题。
- 「翻译」用于选择默认服务和目标语言、管理 API 密钥或接入[自定义 API](#自定义-api)。
- 「关键词」用于编辑语言、服务和网页查询的快捷指令。「词库」可查看本地词典的安装状态。

![在常规设置中预览薄荷、海蓝、浅紫和夜色四种主题，保存后使用夜色主题查词](assets/demos/themes.gif)

可在设置中或右键托盘图标切换「开机自启动」。它默认关闭，开启后在当前 Windows 用户登录时静默运行。移动程序后请在新位置重新开启。要彻底退出程序，在翻译窗口按 Ctrl + Q，或右键托盘图标选择「退出」。

## 离线词典

手动输入和划词使用同一套词典。程序按完整词条匹配，支持英文单词、收录的短语及简繁体中文词条。英文不区分大小写。句子不会拆开逐字拼译。结果区会标明「本地词典」或实际使用的在线服务。网页关键词仍然打开浏览器。

**安装或更新词库**时，将单独的 `MiniTranslation-dictionaries.zip` 解压到 exe 所在目录。目录结构如下。

```text
MiniTranslation-x64.exe
dictionaries/
  en-zh.mtd
  zh-en.mtd
  SOURCES.txt
  ECDICT-License.txt
  CC-BY-SA-4.0.txt
```

「设置 → 词库」可查看两个方向的词条数，打开词库目录或刷新状态。每次查询都按需读取对应文件，替换后下次查询即生效。只保留一个方向也可以，另一个方向将使用在线服务。

也可以在源码目录用 Python 3.9 或更高版本单独下载原始数据并生成索引。运行程序本身无需 Python。

```powershell
python tools/download_dictionary.py
```

默认输出到 `dist\dictionaries`，可以用 `--output` 指定其他词库目录。英译中采用 [ECDICT](https://github.com/skywind3000/ECDICT)，中译英采用 [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict)。分发词库时请保留来源及许可文件。CC-CEDICT 及其转换后的数据采用 [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)。

## 自定义唤起快捷键

在「设置 → 常规」中点击「唤起快捷键」旁的按键，直接按下想用的键，再点「保存」。录入时按 Esc 可取消。

- **双击单键**。录入时按一次 A，之后快速按两次 A 唤起。T、Ctrl 等单键用法相同。字母仍会输入到原应用，建议避开常用字母。翻译框内输入重复字母不会触发唤起。
- **组合键**。如果 Listary 也用双击 Ctrl，可以录入 Ctrl + Alt + T。保存时若提示组合键冲突，请换一组。

## 划词翻译

**默认关闭。** 在「设置 → 常规」中开启「划词翻译」并保存。选中其他应用中的文字后，按 Ctrl + Alt + D 即可翻译。该组合键也可自定义。

![选中 sunflower，按 Ctrl + Alt + D 查看中文释义“向日葵”](assets/demos/selection.gif)

只有按下划词快捷键时，程序才通过 Windows UI Automation 读取选区，按完整原文查询。划词时不读写剪贴板，不解析关键词。例如选中 `yd hello` 会翻译整段文字，不会打开网页。

密码框不支持划词。部分应用不向 Windows 提供选区内容，此时请手动复制并粘贴到翻译框。

## 关键词

用法参考 [Listary 的网络搜索](https://help.listary.com/zh-Hans/web-search)。关键词区分大小写，后面要加空格。可以组合一个服务名和一个目标语言或语言对，临时覆盖默认设置。指定翻译服务后仍然优先查本地词典，未命中时才调用指定服务。

![输入 jp 和空格指定日语，翻译“早上好”，再按 Ctrl + Enter 复制译文](assets/demos/keywords.gif)

| 输入 | 按 Enter 后 |
| --- | --- |
| `你好` | 智能互译模式下译成英语 |
| `jp 早上好` | 译成日语，`jp` 是 `ja` 的别名 |
| `fr>zh bonjour` | 明确指定法语译中文 |
| `dl en 明天见` | 译成英语，本地查不到时使用 DeepL |
| `youdao hello` | 先查本地词典，查不到时使用有道智云 |
| `custom en>ja Good morning` | 用已配置的自定义 API 将英语译成日语 |
| `yd hello` | 用浏览器打开有道词典，其他网页关键词有 `g` 谷歌翻译、`b` 百度翻译、`wiki` 中文维基百科 |
| `\it works` | 翻译原文 `it works`，避免将开头的 `it` 识别为意大利语命令 |

智能互译把中文译成英语，其他语言译成中文。程序按汉字、假名、韩文和西里尔字母推测语种，其余默认英语。纯汉字日文、法语等容易误判，建议直接写语言对。

支持 `zh` 中文、`en` 英语、`ja` 日语、`ko` 韩语、`fr` 法语、`de` 德语、`es` 西班牙语、`ru` 俄语、`it` 意大利语和 `pt` 葡萄牙语。

在「设置 → 关键词」中每行填写一条规则。等号右侧可填语言代码、语言对、服务名或 HTTPS 地址。网址中放一个 `{q}`，程序会自动编码查询内容。如果以前已定义了 `custom` 关键词，原规则优先生效。将其改名后即可使用内置的 `custom` 指令。

```text
英 = en
日中 = ja>zh
ms = microsoft
bing = https://www.bing.com/search?q={q}
```

## 翻译服务

在「设置 → 翻译」中选择默认服务和目标语言，按需填写密钥并保存。清空密钥并保存即可移除对应凭据。各家支持的语言、额度和费用以服务商为准。

MyMemory 的首选译文有时会偏离语境。如果该次响应里还有同一句原文的其他译法，会一并列出，不会重新发送原文。

| 服务与官方文档 | 关键词 | 密钥栏 |
| --- | --- | --- |
| [MyMemory](https://mymemory.translated.net/doc/spec.php) | `mymemory` | 免密钥，每次最多 500 个 UTF-8 字节，另有[每日限额](https://mymemory.translated.net/doc/usagelimits.php) |
| [有道智云](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/index.html) | `youdao` | 绑定文本翻译服务的应用 ID 和应用密钥 |
| [DeepL](https://developers.deepl.com/docs/getting-started/auth) | `deepl` 或 `dl` | 完整 API 密钥，Free 密钥保留 `:fx` 后缀 |
| [Google Cloud Translation](https://docs.cloud.google.com/translate/docs/authentication) | `google` | 启用 Basic v2 的项目 API 密钥 |
| [微软 Azure Translator](https://learn.microsoft.com/zh-cn/azure/ai-services/translator/text-translation/reference/authentication) | `microsoft` | 全局单服务资源填密钥，区域或多服务资源还需填写区域 |
| [自定义 API](#自定义-api) | `custom` | 支持 Bearer 密钥或通过 `{key}` 写入请求体，免认证服务可留空 |

两段凭据用半角竖线分隔，中间不加空格。有道填 `应用ID|应用密钥`，微软的区域资源填 `密钥|区域`，例如 `密钥|eastasia`。

### 自定义 API

在「设置 → 翻译」中将默认服务选为「自定义 API」。程序使用 POST 发送 JSON，接收 JSON 响应。按接口文档填写以下四项后点「保存」。

1. **接口地址**填写完整的 HTTPS 地址，例如 `https://example.com/translate`。请替换为实际接口，不要包含账号、密码、查询参数或 `#` 片段。仅限本机的 `localhost` 和 `127.0.0.1` 可使用 HTTP，可指定端口。
2. **API 密钥**在免认证时可留空。填写后默认通过 `Authorization: Bearer` 请求头发送。如果接口要求把密钥放在 JSON 中，请在密钥栏填写密钥，并在模板内使用 `"api_key":"{key}"`。程序会改为在请求体中填入密钥。**请勿将真实密钥直接写进请求 JSON。**
3. **请求 JSON**留空时使用下方默认模板。自定义模板必须在字符串值中包含 `{text}`，代表待译原文。`{source}` 和 `{target}` 分别代表源语言和目标语言代码。程序会自动处理原文中的引号和换行。
4. **结果路径**留空时会自动识别 `translation`、`translatedText`、`translations` 等常见字段。也可用点号逐层指定字段和从 0 开始的数组下标，例如 `data.0.text`。路径指向字符串数组时，各条译文直接显示为候选项。

默认请求模板如下。

```json
{"text":"{text}","source":"{source}","target":"{target}"}
```

输入 `custom en>ja Good morning` 并按 Enter，程序会发送以下请求体。

```json
{"text":"Good morning","source":"en","target":"ja"}
```

如果服务返回以下 JSON，结果路径可留空或填 `translation`。

```json
{"translation":"おはようございます"}
```

## 隐私与权限

- 输入时在本机解析关键词。提交后，本地词典命中的内容不会发给服务商。未命中时会自动联网，MyMemory 将文本作为 HTTPS 请求的查询参数。网页查询内容可能出现在浏览器历史记录中，请避免提交敏感信息。
- 双击快捷键使用 Windows 原始输入，只跟踪目标键的状态和计时信息。程序不保存翻译历史。
- 设置保存在 `%LOCALAPPDATA%\MiniTranslation\settings.json`，包括明文的关键词、接口地址、请求模板和结果路径。请只在「API 密钥」栏填写密钥。程序使用 Windows 凭据管理器保存密钥，内置服务按服务名区分，自定义 API 按完整接口地址区分。
- 使用自定义 API 时，程序会把待译原文及配置的密钥发送到指定接口。请仅使用可信服务。中英词典命中时不会发送请求。
- 无需管理员权限。自启动使用当前用户的注册表 Run 项。移除程序前先关闭自启动并退出，再删除 exe。需要彻底清理时也可删除上述设置和凭据。

## 构建与测试

### GitHub Actions

[Windows 构建工作流](.github/workflows/release.yml) 使用 Rust 和 MSVC 分别构建 x86、x64，静态链接 C 运行库，并检查 EXE 的目标架构。

- 推送到 `main` 或在 [Actions](https://github.com/moranxichen/MiniTranslation/actions/workflows/release.yml) 中手动运行并留空 `release_tag`，可下载两个版本的 EXE。
- 推送 `v` 开头的版本标签时，两项构建都成功后会创建 GitHub Release，附上两份 EXE。工作流还会单独打包中英词库和许可文件。若词库上游暂时不可用，仍会发布主程序。
- 需要补发已有标签时，从 `main` 手动运行并填写 `release_tag`，例如 `v0.4.0`。工作流会构建该标签的源码，保留已有附件，只补充缺失的文件。

### 本地构建

程序使用 Rust、Win32 和系统自带的 WinHTTP。在 Windows 上安装 Rust 稳定版 MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK，然后在仓库根目录运行以下命令。

```powershell
cargo test --locked
cargo build --locked --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item -LiteralPath .\target\release\MiniTranslation.exe -Destination .\dist\MiniTranslation.exe
.\dist\MiniTranslation.exe
```

默认测试不调用翻译接口。可以单独运行 `cargo test --locked live_mymemory -- --ignored`，它会向 MyMemory 发送 `Hello world`，检查是否返回中文。

独立词库可另外构建并打包。将生成的压缩包解压至程序所在目录即可使用。

```powershell
python tools/download_dictionary.py
Compress-Archive -LiteralPath .\dist\dictionaries -DestinationPath .\dist\MiniTranslation-dictionaries.zip -Force
```

程序源码采用 [MIT 许可证](LICENSE)。独立词库的许可见上方「离线词典」。
