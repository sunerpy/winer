---
layout: home
title: winer：英雄联盟客户端助手
titleTemplate: false
description: 选人时看清每位队友的近期战绩和档位，翻完任何人的战绩，把接受对局、选用英雄和开局喊话交给它。只做 Windows 版，在国服客户端上实测。

hero:
  name: winer
  text: 英雄联盟客户端助手
  tagline: 选人时看清每位队友的近期战绩和档位，按名称翻完任何人的战绩，把接受对局、选用英雄和开局喊话交给它。只做 Windows 版，在国服客户端上实测。
  actions:
    - theme: brand
      text: 安装
      link: /guide/install
    - theme: alt
      text: 快速开始
      link: /guide/quick-start
    - theme: alt
      text: GitHub
      link: https://github.com/sunerpy/winer

home:
  facts:
    - term: 运行环境
      text: 64 位 Windows 10 或 11，腾讯客户端（国服）实测；安装到当前用户，不需要管理员权限。
    - term: 工作方式
      text: 只使用客户端在本机开放的接口，不读取游戏内存，不修改游戏文件。

  visual:
    desktop:
      light: /screens/live.webp
      dark: /screens/live.webp
      width: 1920
      height: 1035
      alt: 游戏中的对局分析（海克斯大乱斗，月辉主题）：两队并排，左边我方、右边敌方，同一行的两人放在一起比；每人一张卡，写着开黑、档位、称号、段位、近期胜率、KDA、连胜连败、WeGame 生涯、所选英雄的场次和熟练度，下面是最近的每一局。玩家名字已经遮住。

  index:
    title: winer 能做什么
    intro: 全部功能一览。每一项自动化都默认关闭，并且可以限定在哪些模式里生效。
    groups:
      - name: 对局
        items:
          - title: 对局分析
            body: 选人和游戏中列出双方玩家的段位（峡谷对局里带排位场次）、近期胜率（只算当前模式）、所选英雄的近期场次和熟练度、KDA 和最近每一局，标出红蓝方和开黑的队友；能看到敌方时可以切到两队并排，按分路对位，拖动把手调整顺序。
            status: available
            link: /guide/live
          - title: 评级与毒舌称号
            body: 默认把一队五人排成峡谷五档，每档配一句评语；也可以按固定分段评 S+ 到 F，或者用马系、自定义档位。
            status: available
            link: /rating
          - title: 战力喊话
            body: 按档位排好的聊天内容，一键发到队伍或只给自己看，也可以每局自动发送；第一行带上红蓝方和 winer 署名。
            status: available
            link: /guide/live#战力喊话
          - title: 快捷喊话
            body: 最多 10 条自己写的快捷消息，各按一个快捷键发出；也能随机发一句自己写的语句。选人时发到选人聊天，游戏中可以输入聊天。
            status: experimental
            link: /guide/live#快捷喊话
          - title: 选人快捷语
            body: 点一下快捷语发给某位队友，楼层和英雄自动填好；可选在点「交换」时自动发出、交换成功后道谢。
            status: experimental
            link: /guide/live#选人快捷语
          - title: 大乱斗备选席
            body: 点一下换成备选席上的英雄，冷却一过就换上；设好心愿英雄后自动换。
            status: available
            link: /guide/live#大乱斗的备选席
          - title: 配装推荐
            body: 选人时、游戏中和空闲时都能看英雄的出装、符文、召唤师技能、技能加点和对位，斗魂竞技场和海克斯大乱斗还有强化符文的强弱。
            status: available
            link: /guide/live#配装推荐
      - name: 战绩
        items:
          - title: 完整战绩
            body: 按名称查任何人，分页翻完整个历史；左边是对局列表，右边是选中的那一局，可以按模式、胜负、MVP、英雄和时间筛选。
            status: available
            link: /guide/history
          - title: MVP 与成就徽章
            body: 每一局标出 MVP、SVP，以及多杀、超神、一血、各项最多和逃兵。
            status: available
            link: /guide/history#每一局
          - title: 本局表现
            body: 选中一局先看评价：评级徽章、称号与来由、评语，伤害、承伤、经济等六项在全场排第几，以及双方的击杀、经济和推塔对比。
            status: available
            link: /guide/history#本局表现
          - title: 记分板
            body: 单局评分与 S+ 到 F 的评级、伤害占比、承伤、参团率、经济和装备，全场最高的数值单独标出。
            status: available
            link: /guide/history#记分板
          - title: 分享战绩
            body: 个人、全场、近期战绩三种卡片，多选最多 10 场再做一张；复制图片、保存图片或复制文字，微信、QQ 开着时复制后一键切过去。
            status: available
            link: /guide/history#分享战绩
          - title: 玩家标记
            body: 给玩家标「大神」「带不动」等五种标记并写一句备注，只存在本机；他再进你的对局时提醒一次，客户端选人页里给标记过的队友那一行加色条。
            status: available
            link: /guide/settings#玩家标记
      - name: 自动化
        items:
          - title: 自动接受对局
            body: 匹配成功后自动接受，可以设置等待几秒。
            status: available
            link: /guide/automation#匹配成功
          - title: 自动选择与禁用
            body: 按分路的英雄顺序自动选择和禁用，跳过已被选走、禁用或队友亮出的英雄。
            status: available
            link: /guide/automation#英雄选择与禁用
          - title: 自动返回房间
            body: 对局结束后自动回到房间，继续排下一局。
            status: available
            link: /guide/automation#对局结束
          - title: 符文与召唤师技能
            body: 把改好的符文和召唤师技能存成「我的方案」，锁定英雄后自动换上，没有方案时也可以换上推荐；选人时客户端右下角有面板，可以一键切换。
            status: available
            link: /guide/automation#符文与召唤师技能
          - title: 装备方案
            body: 锁定英雄后把配装推荐写成这个英雄的装备方案，只改 winer 自己写的。
            status: experimental
            link: /guide/automation#装备方案
      - name: 客户端与工具
        items:
          - title: 客户端插件
            body: winer 自带 Pengu Loader 并自动装好，把队友战绩、档位和称号写进选人界面，备选席英雄点击即换。
            status: available
            link: /guide/client
          - title: 在线状态与签名
            body: 切换在线、离开和隐身，修改个性签名，重启卡住的客户端界面。
            status: available
            link: /guide/settings#工具
          - title: 个性化外观
            body: 十三套主题，可搭配强调色和名片封面。客户端里的队友资料和配装面板也能单独换肤。
            status: available
            link: /guide/settings#设置

  steps:
    title: 从安装到第一次喊话
    items:
      - title: 安装
        body: 点「下载 Windows 版」获取安装包，或复制下方「安装」中的 PowerShell 命令。
      - title: 连接客户端
        body: 登录客户端后打开 winer。国服客户端以管理员身份运行时，winer 会请求以管理员身份重启，选「是」即可；客户端插件随后自动装好。
      - title: 进入英雄选择
        body: 对局页列出每位队友的战绩和档位，点「发送到队伍」把战力喊话发给队友。

  shots:
    history:
      light: /screens/history.webp
      dark: /screens/history.webp
      width: 1920
      height: 1035
      alt: 战绩页（月辉主题）：上方是资料条和筛选栏；左边是分页的对局列表，每局写着胜负、MVP 或 SVP、模式、时间、职责、击杀/死亡/助攻、评分和评级；右边是选中的一局海克斯大乱斗，凯特琳拿了 MVP：本局表现里的评级徽章、称号、评语和六项数据的全场排名，双方对比，以及记分板。玩家名字和对局编号已经遮住。
    share:
      light: /screens/share.webp
      dark: /screens/share.webp
      width: 1080
      height: 900
      alt: 一张保存下来的全场卡的上半部分：英雄原画上写着模式、时间和版本，胜利和击杀/死亡/助攻，MVP 评级徽章，称号峡谷公务员和来由、评语，三杀和杀人最多两个成就，本局表现的六项排名，以及双方对比。下面的两队记分板没有截进来。
    rating:
      light: /screens/rating.webp
      dark: /screens/rating.webp
      width: 1126
      height: 823
      alt: 设置 › 评级：七种评级方案（峡谷五档、峡谷八档、马系宇宙、赛马五档、赛马三档、峡谷食物链和自定义）和毒舌称号开关。

  privacy:
    title: 各项功能的连接
    intro: winer 没有账号，也不需要登录。下面是各项功能连接的地址。
    sendsLabel: 发送
    modes:
      - name: 本机的客户端
        sends: 客户端自己生成的本地凭证
        detail: 读取召唤师、对局和战绩，执行你打开的自动化。
      - name: 所在大区的战绩服务器
        sends: 客户端登录时拿到的访问令牌
        detail: 分页读取战绩；连不上时退回客户端的最近 20 场。
      - name: 腾讯掌上英雄联盟、OP.GG 与 ARAM.GG
        sends: 英雄、模式、分路和版本
        detail: 配装推荐的公开统计，只读取对局页上显示的英雄；可以关闭。
      - name: ARAM.GG、download.firlab.app 与 GitHub
        sends: 普通的网页请求
        detail: 获取海克斯符文的效果说明（可以关闭），检查和下载更新。download.firlab.app 是 FirLab 的下载域名，由 Cloudflare R2 提供。
      - name: jsDelivr 与 GitHub
        sends: 普通的网页请求
        detail: 只在你点了下载时，下载快捷喊话用的在线语录。
---

<HomeIndex />

<HomeSteps />

<SplitBlock proof="screen" shot="history">

## 任何人的战绩，一页一页翻完

腾讯客户端自己的接口只给最近 20 场。winer 向所在大区的战绩服务器分页查询，所以能翻完整个历史。左边是对局列表，
右边是选中的那一局，可以按模式、胜负、MVP、英雄和时间筛选。

每一局都标出 MVP、SVP 和本局成就：双杀到五杀、超神、一血、各项最多，以及被系统判定挂机的逃兵。选中一局，先看
本局表现：评级、称号、评语和六项数据在全场的排名；再往下是双方对比和带单局评分的完整记分板。

[战绩与成就](/guide/history) · [评级说明](/rating)

</SplitBlock>

<SplitBlock proof="screen" shot="share" flip>

## 打得好的一局，做成图发出去

个人卡写着评级、称号、评语和六项数据在全场的排名；全场卡在本人的评价下面列出双方对比和两队每个人；近期战绩卡汇总
筛选后的对局。多选最多 10 场，还能单独做一张。

复制图片、保存图片或复制文字；微信或 QQ 开着时，点一下复制并切过去，在聊天窗口按 `Ctrl` + `V` 发送。图上从不出现
`#编号`、对局 ID 和备注，名字也可以不印。

[分享战绩](/guide/history#分享战绩)

</SplitBlock>

<SplitBlock proof="screen" shot="rating">

## 评级有梗，依据写得清清楚楚

默认的峡谷五档把一队五人从峡谷通天代排到纯正牛马，每档配一句评语，三连胜的队友会被叫作「版本答案」。不想和队友
比，就换成按固定分段评 S+ 到 F 的峡谷八档。

近期战力、单局评分、每个称号的条件和每条成就的规则，全部写在设置和文档里，不靠猜。

[评级说明](/rating) · [对局分析与喊话](/guide/live)

</SplitBlock>

<HomePrivacy />

## 安装

::: code-group

```powershell [一行命令]
try { $s = Invoke-RestMethod https://download.firlab.app/winer/install.ps1 -TimeoutSec 10 -MaximumRedirection 0 -ErrorAction Stop } catch { $s = Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop }; & ([scriptblock]::Create($s))
```

```powershell [GitHub]
$env:WINER_DOWNLOAD_SOURCE = "github"; Invoke-RestMethod https://github.com/sunerpy/winer/releases/latest/download/install.ps1 -ErrorAction Stop | Invoke-Expression
```

```powershell [指定版本]
$env:WINER_VERSION = "0.0.1"
Invoke-RestMethod https://github.com/sunerpy/winer/releases/download/v0.0.1/install.ps1 | Invoke-Expression
```

:::

默认先从 `download.firlab.app`（Cloudflare R2）下载，连接失败时改用 GitHub。脚本按同一来源、同一版本的 `SHA256SUMS`
校验，通过后才静默安装。也可以在
[GitHub Releases](https://github.com/sunerpy/winer/releases) 下载 `winer_<版本>_x64-setup.exe` 双击安装。
[安装指南](/guide/install)介绍了校验、更新和卸载。

## 反馈

报告问题、提出建议：[GitHub Issues](https://github.com/sunerpy/winer/issues)，或者加入 QQ 交流群「winer交流群」
（群号 1109319256，[入群链接](https://qm.qq.com/q/DV1thxtEWe)）。
