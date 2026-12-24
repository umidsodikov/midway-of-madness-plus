<p align="center"><img src="logo/logo_128.png" alt="Midway of Madness Plus 标志" width="96"></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <b>简体中文</b></p>

# Midway of Madness Plus

Dota 2 **Midway of Madness** 活动的实时助手。它跟随你的对局，告诉你该选哪个英雄、每次商店买什么以及购买顺序、拿哪个奖励、学哪个技能。提示直接显示在游戏画面上。

**[下载最新版本](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest)**，解压后打开 `Midway of Madness Plus v2.exe`。支持 Windows 10/11，无需安装。

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/A3V32CX8CF)

![在 Dota 商店上按顺序标出购买内容](docs/screenshots/zh-CN/shop-marks.png)

*图中应用为中文，Dota 本身为英文。*

## 功能

### 商店
购买顺序直接标在 Dota 商店上：**购买 1、2、3**，并按你的金钱安排。标记只是图像，点击会直接传给游戏，商店关闭后标记随即消失。

- **整件物品**：需要点击顶部大图标时，标记就在那个图标上。**合成**表示配件已经齐全。
- **锁定**：这一列以后会用到。**刷新**：这里已经没有适合你出装的东西。
- **强化**只在物有所值时才会推荐，需要时还会说明放进哪件物品。
- **不靠猜**：无法确定的价格会显示 **?**，而不是给出错误的建议。

<img src="docs/screenshots/zh-CN/buy-next.png" alt="窗口中的同一计划，并显示还差多少" width="560">

### 能够完成的出装
为你的英雄给出一局金钱买得起的目标出装，显示每件物品还差多少、下一个配件是什么。有余钱时可买的物品单独列出。

**更多选择**会展开其他可合成的物品及其配件。**后期胜率高的物品**显示公开对局中你的英雄持有该成品物品时的胜率。昂贵物品看起来更好，因为获胜的对局更长。

点击后期物品可查看合成方式。把鼠标移到任意物品、强化或纪念品上，即可查看效果。

<img src="docs/screenshots/zh-CN/target-build.png" alt="目标出装、正在合成的物品、额外选择和后期物品" width="480">
<img src="docs/screenshots/zh-CN/more-options.png" alt="更多选择：每件物品及其配件" width="480">
<img src="docs/screenshots/zh-CN/late-game-items.png" alt="后期物品的效果和合成方式" width="640">

### 选择英雄
在选人界面和窗口中显示最适合当前队伍的英雄及理由。成就仍需要的英雄会排得更靠前。

<img src="docs/screenshots/zh-CN/hero-popup.png" alt="选人界面上的三个最佳英雄" width="700">
<img src="docs/screenshots/zh-CN/pick-a-hero.png" alt="窗口中更完整的英雄列表" width="700">

### 奖励
告诉你在炸毛怪、小丑以及老铁、复印哥、蛋叔等访客那里该选什么。

<img src="docs/screenshots/zh-CN/reward-popup.png" alt="标出最佳奖励" width="700">

### 技能、英雄提示和下一个首领
有可用技能点时弹出小提示，并显示之后几级的加点顺序，以及应对下一个首领的方法。

<img src="docs/screenshots/zh-CN/skill-popup.png" alt="英雄旁边的技能提示" width="700">
<img src="docs/screenshots/zh-CN/skills-and-boss.png" alt="英雄提示、加点顺序和下一个首领" width="460">

### 你的队伍
显示队伍擅长什么、缺少什么。在游戏中点击队友，其物品就会显示在这里。**队伍已有**会自动勾选光环和团队物品，也可以手动勾选。已勾选的物品不会再向你推荐。

<img src="docs/screenshots/zh-CN/team.png" alt="队友物品、队伍已有的物品和队伍强项" width="560">

### 一个窗口看全部
适合放在第二个显示器上。另有只显示下一次购买、技能和奖励的精简窗口，以及适合单屏玩家、显示在游戏上方的大型面板。

<img src="docs/screenshots/zh-CN/main-window.png" alt="对局中的窗口" width="800">
<img src="docs/screenshots/zh-CN/compact-window.png" alt="精简窗口" width="320">

### 收藏与成就
获得古董和纪念品时会自动勾选。点击古董可查看属性加成、效果、配方和适合的英雄。在 Dota 中把鼠标移到成就上，进度就会被记录，也可以用**添加截图**添加截图。本应用始终以胜利为目标：只有在强度相近时，才会优先推荐你还缺的。**我的数据**显示你过去的对局，只有你自己能看到。

<img src="docs/screenshots/zh-CN/collection.png" alt="古董和纪念品" width="700">
<img src="docs/screenshots/zh-CN/achievements.png" alt="成就进度" width="700">

### 上一局
没有对局时，窗口会显示上一局的表现：时长、死亡次数、金钱、做得好的地方、不足之处以及每次商店。你的物品价值会与相同难度的公开对局比较。

<img src="docs/screenshots/zh-CN/last-run.png" alt="上一局" width="800">

### 语言
应用支持简体中文、英语、俄语、西班牙语和巴西葡萄牙语，并使用 Dota 的官方名称。语言默认取自 Dota，也可以在 **设置 > 语言** 中更改。

应用从屏幕读取 Dota 的文字，因此 Dota 的语言也有影响：

| Dota 的语言 | 屏幕读取 |
|---|---|
| 英语 | 已用真实对局的截图测试 |
| 俄语、西班牙语、巴西葡萄牙语 | 新功能：仅用把英文替换为 Dota 对应文字的截图测试过，尚未在真实对局中验证 |
| 简体中文 | 新功能：用同样的方法测试过，尚未在真实对局中验证。价格处显示 **?** 的情况会稍多一些 |

**用中文或俄语玩 Dota？** 应用需要该语言的 Windows 文字识别。相同语言的 Windows 通常已经自带。如果没有，请打开 Windows 设置，进入**时间和语言 > 语言和区域**（Windows 10 中为**语言**），点击**添加语言**，添加**中文（简体，中国）**或**俄语**。不需要更改 Windows 的显示语言。缺少时应用会提示，并提供打开该设置的按钮。

如果读取有误，请附上截图[告诉我们](https://github.com/umidsodikov/midway-of-madness-plus/issues)。在此之前，可以用英文版 Dota 游戏，同时让应用保持中文。

### 设置
每项功能都有自己的开关。

<img src="docs/screenshots/zh-CN/settings.png" alt="设置" width="800">

### 从真实对局中学习
物品、纪念品、强化、英雄和整支队伍的评分来自数十万场公开的活动对局，有胜有负，难度越高权重越大。其中大部分来自 [DC Build Brain](https://github.com/madonchik123/dc-build-brain)，它读取公开录像并分享结果。应用会自动下载更新的数据。

**没有任何攻略能赢下每一局。** 本应用依据的是公开对局中最常获胜的选择。下表是那些对局的胜率。那些玩家并没有使用本应用，而且高手本来也可能选得更好，所以这只是参考，并不是保证。

| 难度 | 所有对局胜率 | 打到最终首领的玩家胜率 | 同上，且选择评分最高 |
|---|---|---|---|
| 小丑 | 76% | 85% | 95% |
| 王牌小丑 | 69% | 82% | 93% |
| 宫廷小丑 | 43% | 62% | 79% |
| 花衣小丑 | 21% | 43% | 60% |
| 木偶王 | 35% | 57% | 74% |
| 疯魔（6） | 21% | 40% | 59% |
| 7 级 | 20% | 37% | 52% |
| 8 级及以上 | 28% | 46% | 65% |

“选择评分最高”指物品、纪念品和强化被模型评分最高的 20% 玩家，与相同英雄、相同难度且金钱相近的玩家比较。数据来自模型没有学习过的对局。

## 它不做什么

Dota 不会向应用提供你的活动进度，因此应用无法自行载入全部进度：

- **成就不会自动同步。** 在 Dota 中打开活动的成就界面，把鼠标指向某个成就，应用就会从提示框中复制进度，列表打开时的截图也可以。再指一次即可更新。
- **首次启动时不会载入你的收藏。** 把鼠标指向古董和纪念品的成就，即可复制你已有的内容，也可以在应用中点击来手动勾选。
- **不包含使用应用之前的对局。** **我的数据**只显示应用开启期间的对局。
- **只有应用运行时才会记录新的古董和纪念品。** 击败第一个首领后，纪念品才算数。
- **它可能会漏掉一些内容**，因为成就和纪念品是从屏幕上读取的。另外有两对纪念品的图片完全相同，偶尔需要你自己勾选。

## 安装设置

1. 从 [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest) 下载 zip 并解压。
2. 打开 **`Midway of Madness Plus v2.exe`**。“设置向导”窗口会显示缺少什么，每一项旁边都有按钮。
3. Dota 需要一个启动选项，否则不会发送游戏数据。在 Steam 中：**库** > 右键点击 **Dota 2** > **属性** > **启动选项**，添加 `-gamestateintegration`，然后重启 Dota。
4. 在 Dota 的视频设置中选择**无边框窗口模式**，这样标记才能显示在游戏上方。

之后直接开始游戏即可，英雄和对局会自动识别。

**从旧版本升级？** 首次启动前，把解压出的 `v2` 文件夹放进旧程序的文件夹。收藏、成就和过去的对局会被复制过来，旧文件保持不变。请先关闭旧程序：两个同时打开时，标记会显示两次。

| 按键 | 作用 |
|---|---|
| Ctrl+Alt+M | 开关标记 |
| Ctrl+Alt+K | 开关大型面板 |
| Ctrl+Alt+J | 重新读取商店 |

可以在设置中更改按键。如果某个按键已被其他程序占用，窗口会提示。

## Linux

新版本，尚未在真实对局中测试：已在 X11、GNOME、KDE Plasma 和 sway 上用真实商店截图测试。
欢迎[反馈](https://github.com/umidsodikov/midway-of-madness-plus/issues)哪些功能正常、哪些不正常。

1. 从 [Releases](https://github.com/umidsodikov/midway-of-madness-plus/releases/latest) 下载 `linux` 压缩包，解压后在终端中运行 `./midway-of-madness-plus`。
   `./add-to-menu.sh` 可把它加入程序菜单。
2. 在 Steam 中把 Dota 的启动选项设为 `SDL_VIDEO_DRIVER=x11 %command% -gamestateintegration`。在 Wayland 桌面上，缺少前半部分就无法在 Dota 上显示标记。
3. 在设置窗口中点击 Dota 文件旁边的按钮，重新启动 Dota，并在其视频设置中选择无边框窗口。

窗口会在 Chrome、Chromium、Brave、Vivaldi 或 Edge 中以无标签页的方式打开，否则使用默认浏览器。在 Steam Deck 上仅支持桌面模式。
在 Linux 上读取俄语或中文的 Dota 无需另外安装任何东西。

## 常见问题

**使用安全吗？** 应用只使用 Dota 通过 Valve 官方 Game State Integration 发送的数据，以及你屏幕上可见的内容。它不读取游戏内存，不注入任何东西，也不会替你点击或输入。

**没有游戏数据。** 检查第 3 步的启动选项并重启 Dota。**设置 > 检查设置**会显示缺少哪一步。应用只在你自己的电脑上接收数据（`localhost:3040`）。

**看不到标记。** 把 Dota 设为无边框窗口模式，并检查设置中的 **Dota 商店标记**。

**无法启动。** 需要 Microsoft Edge WebView2，大多数 Windows 10/11 电脑上已经自带。

**Windows 提示未知发布者。** 程序没有签名。全部源代码都在这里，你也可以自行构建。

**我的数据在哪里？** 在程序旁边的 `data` 文件夹中。更新时替换程序并保留该文件夹。

## 开发者

项目结构和构建方法请看英文说明：[For developers](README.md#for-developers)。

## 支持

本应用免费。如果它对你有帮助，可以在 Ko-fi 上支持它：点击按钮或扫描二维码。

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/A3V32CX8CF)

<a href="https://ko-fi.com/A3V32CX8CF"><img src="docs/support-qr.png" alt="打开 Ko-fi 页面的二维码" width="160"></a>

## 致谢

- **[DC Build Brain](https://github.com/madonchik123/dc-build-brain)**，作者 madonchik123：本应用所学习的对局数据的主要来源。感谢分享。
- [OpenDota](https://www.opendota.com)：公开比赛数据。
- [Midway of Madness wiki](https://midway-of-madness-wiki.pages.dev/)：物品、纪念品、强化和图片。

本项目与 Valve 无关，也未获其认可。Dota 2 是 Valve Corporation 的商标。

## 许可证

[MIT](LICENSE)。`src/vendor-wv` 中的 WebView2 加载器文件属于 Microsoft，并保留其自身的许可证。
