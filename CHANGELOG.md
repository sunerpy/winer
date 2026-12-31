# Changelog

## [0.0.32](https://github.com/sunerpy/winer/compare/v0.0.31...v0.0.32) (2026-12-31)


### 新功能

* 大乱斗心愿英雄新增「换人时机」：默认仍尽早尝试，也可只看备选席提示、自己点换 ([#77](https://github.com/sunerpy/winer/issues/77)) ([2440b3f](https://github.com/sunerpy/winer/commit/2440b3f285346ad14fd4dd1b54fb0ff9883148f3))

## [0.0.31](https://github.com/sunerpy/winer/compare/v0.0.30...v0.0.31) (2026-12-22)


### 新功能

* 为大陆网络配置了下载源：检查更新、下载安装包和一行命令安装默认先走这个下载源，连不上时自动改用 GitHub；从旧版本升级到这一版也会走它 ([#75](https://github.com/sunerpy/winer/issues/75)) ([46c02a0](https://github.com/sunerpy/winer/commit/46c02a09bb5918c4feb5fd84a25dd5037878b519))


### 问题修复

* 游戏开始后，客户端给出的我方名单少了队友时，按英雄选择阶段的座位把他补回对局分析，照常读取战绩、评定档位 ([#75](https://github.com/sunerpy/winer/issues/75)) ([46c02a0](https://github.com/sunerpy/winer/commit/46c02a09bb5918c4feb5fd84a25dd5037878b519))

## [0.0.30](https://github.com/sunerpy/winer/compare/v0.0.29...v0.0.30) (2026-12-20)


### 新功能

* 「设置 › 外观」新增月辉、鎏金、霓虹、春樱、墨影、极光、青岚、赤焰和街机九套主题，可自由搭配强调色和名片封面 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 客户端里的队友资料卡、战绩和配装面板可跟随桌面主题，也可以单独换肤。选人时悬停队友所在行可看资料，点击可看最近十场战绩 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 对局分析默认一次看一队，也可切换到「并排对比」。窗口变窄时自动显示一队，拉宽后恢复并排 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 对局详情、赛后战报和 WeGame 生涯数据收进「对局页设置」。按 Ctrl K 搜索设置，可以直接跳到折叠的选项 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 概览把最近对局移到更靠前的位置。宽屏可同时查看英雄、装备、伤害、补刀和参团率，超宽屏采用三栏布局 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 首次升级到新版时，桌面主题会切换到「月辉」一次。想用回原来的主题，可在「设置 › 外观」中切换，之后的选择会保留 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))


### 问题修复

* 修复设置搜索里长内容挤掉选项名称，以及放大字号后搜索框可能超出窗口的问题 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))
* 修复选人时鼠标移向资料卡却切到其他队友，以及点击浮层可能误触下方控件的问题 ([#70](https://github.com/sunerpy/winer/issues/70)) ([c28b468](https://github.com/sunerpy/winer/commit/c28b468fd1018b0f4b8fa8332bdb8fa06ee345bb))

## [0.0.29](https://github.com/sunerpy/winer/compare/v0.0.28...v0.0.29) (2026-12-19)


### 新功能

* 「快捷喊话」新增实验性的「自定义发送间隔」（0.1–3 秒） ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 「我的备注」改为侧栏的「玩家标记」（Ctrl 8）：可以把玩家标记为大神、靠谱、带不动（原「坑」）、喷子或演员，标记过的队友进到你的对局时提醒你（对面的玩家默认不提醒），客户端选人界面里高亮显示；标记只存在本机，可以导出、导入和清空 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 「我的方案」可以逐套管理（自动化 › 符文与召唤师技能 › 管理）：方案连同出装一起保存，可以改召唤师技能、复制到别的模式或分路、删除 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 「自动应用我的方案」（原「自动配置符文和召唤师技能」）更新后对所有人默认打开，锁定英雄后换上你保存的方案；「没有我的方案时用推荐」改为默认关闭 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 单局评分改为按这一局的职责来评，各职责的平均分更接近，峡谷的辅助更容易评上 MVP；战绩和记分板标出每局的职责，近期战力随之重新标定 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 客户端选人界面：队友名字下改为彩色标签（档位、近期胜率、KDA），选了英雄后换成本英雄的场次胜率和熟练度 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 客户端选人界面：鼠标放到队友那一行上立刻弹出信息卡（段位、战力、近期数据、本英雄和熟练度），点图钉可以固定，方便截图 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 客户端选人界面的符文面板改为按「当前、我的方案、推荐」排列，我的方案那一行直接列出符文、召唤师技能和出装件数，点「应用」一键换上；每次选人默认展开 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 对局页：每位玩家显示所用英雄的场次胜率和熟练度，召唤师峡谷对局显示排位场次和胜率，并写明近期战绩算的是哪个模式 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 对局页的双方改为左右并排对比，同一行就是对位（双方都有分路时按上野中下辅排），可以拖动调整顺序，只对这一局有效 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 开着却不起作用的设置会在它那一行写明原因和去修的链接，概览和状态栏显示「N 项生效 · M 项需处理」；按 Ctrl K 可以搜索全部设置；每条动态和提示都写明来自哪个开关，点一下就跳过去 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 新增「对局详情」：游戏中按住快捷键，查看双方十人的段位、排位战绩、近期数据和所选英雄数据；在「对局」页设置快捷键，从 WeGame 启动的游戏需要 winer 以管理员身份运行，那里会提示 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 新增「能力评价」（概览页、战绩页）：按职责画出击杀、生存、输出等七项能力的雷达图，和同模式、同职责的抽样玩家比较 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 新增「赛后喊话」（快捷喊话页）：写几句话、设一个快捷键，游戏里按一下逐句发到所有人聊天，每句间隔默认 0.1 秒；需要打开本页的「在游戏里输入」 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 新增「赛后战报」：匹配来的对局结束后，在客户端所在屏幕的右下角弹出本队五人的评分和 MVP/SVP，可以一键复制分享图或发到微信、QQ，按住标题可以拖动，不抢焦点，到时自动收起（自定义、人机和斗魂竞技场不弹）；在「对局」页设置，默认打开 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 新增实验功能「WeGame 生涯数据」（默认关闭，在「对局」页）：扫码登录 WeGame 后，选人和对局中显示玩家所选英雄的生涯场次和胜率（WeGame 的数据不含大乱斗） ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 更新后打开 winer 时会介绍本版新功能，以后也可以在 设置 › 关于 里再看 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 每个功能的设置只放在它自己的页面：配装推荐、选人推荐和数据源从「设置 › 通用」搬到「自动化」，分享图的默认值搬到「战绩 › 更多」；概览上不再放开关，只留一行汇总 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 看过的战绩保存在本机（默认最多 256 MB，在 设置 › 关于 › 存储空间 调整或清除），看过的玩家直接从本机打开，不开客户端也能查看自己和看过的玩家 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 设置 › 关于 新增「公众号」，建议用微信扫码关注 winer 的公众号「FirLab」；winer 每个版本最多提示一次，关注与否不影响任何功能 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 设置 › 关于 新增「支持 winer」，可以去 GitHub 给 winer 点 Star；winer 每个版本最多提示两次，相隔至少 14 天，不点不影响任何功能 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 选人中你自己改过的符文和召唤师技能不会被换掉，英雄换走再换回时也换回你改的 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))


### 问题修复

* 「自动换心愿英雄」更可靠：英雄真的到手才算换成，冷却中不再请求一两次就放弃，你自己换了英雄后这次选人不再自动换回去 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 单双排和灵活组排的选人和游戏中，对局页显示这个队列自己的段位 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 同一局在战绩列表、记分板和分享卡上的评分和 MVP、SVP 保持一致；打开记分板时战绩服务器繁忙会自动重试 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 在结算页关掉客户端时，不再弹出「自动操作失败」 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 游戏里按着空格、Tab 等键时，快捷喊话和战力喊话也能发出；发送前会先松开还按着的 Ctrl、Alt、Shift，之后要用这些组合键请重新按下；上一句没发完时再按，「动态」里会写明 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 点备选席上还在冷却的英雄，冷却一过就换上；这个开关改名为「在客户端里随时点换备选席英雄」，和自动换心愿英雄一起放在「自动化 › 备选席」 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))
* 选人中途才连上客户端时，不再改动已锁定英雄的符文、召唤师技能和装备方案 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))


### 性能优化

* 快捷喊话和战力喊话在游戏里发得更快：整条消息一次输入，不再逐字输入 ([#68](https://github.com/sunerpy/winer/issues/68)) ([76a77c2](https://github.com/sunerpy/winer/commit/76a77c2ff4eac1b4d7904e19c3c0808686f4e559))

## [0.0.27](https://github.com/sunerpy/winer/compare/v0.0.26...v0.0.27) (2026-11-30)


### 新功能

* MVP 标记改用 winer 标志的金色：战绩列表、对局详情、概览、分享图和客户端里的战绩卡都一样，不再跟随主题色 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 全场分享卡加入本人评价：评级徽章、称号与理由、评语和本局六项排名 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 分享时可一键复制并切到已打开的微信或 QQ，在聊天窗口按 Ctrl+V 发送 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 战绩页改成左侧分页列表、右侧对局详情：新增 MVP/SVP、英雄、时间、高光等筛选，从概览点开某一局、从队友战绩返回原局，单栏窗口点开即看详情 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 战绩页新增刷新按钮，读取最新对局和段位 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 新增分享战绩：个人、全场、近期战绩三种卡片，带评级徽章、称号、评语和本局排名，可复制图片、保存图片或复制文字；多选最多 10 场一起分享 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 设置里新增分享图默认项：默认显示我的名字、默认显示其他玩家名字、分享这一局默认打开的卡片 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))


### 问题修复

* 分享图上长度在限制内的玩家名字完整显示，不再被省略号截断 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))
* 战绩服务器繁忙时，选了稀有筛选也不会一直往下读取全部战绩，改为点「继续读取」再读一批 ([#62](https://github.com/sunerpy/winer/issues/62)) ([750e122](https://github.com/sunerpy/winer/commit/750e122a147d46cff0664ef7026f9252d9ca6f4b))

## [0.0.26](https://github.com/sunerpy/winer/compare/v0.0.25...v0.0.26) (2026-11-27)


### 新功能

* 「设置 › 关于」新增「自动检查更新」开关，默认开启：启动 20 秒后检查一次，运行期间每 6 小时再检查一次，发现新版本就在后台下载并校验签名；关闭后只在你点「检查更新」时联网 ([#60](https://github.com/sunerpy/winer/issues/60)) ([4787518](https://github.com/sunerpy/winer/commit/4787518115cb7072639ac1613aad2e5c16628003))
* 新版本下载完成后，点标题栏的「重启以更新」即可静默安装并重新打开 winer，不再弹窗二次确认 ([#60](https://github.com/sunerpy/winer/issues/60)) ([4787518](https://github.com/sunerpy/winer/commit/4787518115cb7072639ac1613aad2e5c16628003))

## [0.0.25](https://github.com/sunerpy/winer/compare/v0.0.24...v0.0.25) (2026-11-27)


### 新功能

* 「反击」更名为「快捷喊话」，可以添加最多 10 条自己的快捷消息，每条绑定一个快捷键，选择发到队伍或全体 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 「快捷语」并入「快捷喊话」页，成为它的第二个标签 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 单局评分计入为队友治疗和提供护盾：超出全场平均的部分加分，辅助英雄加得更多 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 战绩记分板新增「治疗」一列，数值和客户端一致（含自己的回复），全场最多的标出「治疗最多」；下方小字是为队友治疗和提供护盾的量 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 海克斯大乱斗不再配置符文；右下角面板改为显示召唤师技能、强化符文（按稀有度着色，带评级、名称和悬停说明）和推荐出装，可一键写入装备方案 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 选人时客户端右下角新增符文面板，显示当前和推荐的符文、召唤师技能，一键应用推荐、保存为我的方案或恢复推荐 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 锁定英雄后自动换上推荐的符文和召唤师技能，不再沿用上一局；改好的配置可以保存为「我的方案」，按英雄和模式分开保存，排位和匹配再按分路，以后先用你的方案 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))


### 问题修复

* winer 更新客户端插件后，会在客户端空闲时重载一次界面，新插件不必等到下次启动客户端才生效 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 修复选人匿名时部分玩家无法查询战绩的问题；可以还原身份的正常查询，异常身份仍保持隐藏 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))
* 房间页面上也显示「房间成员」悬浮条；悬浮条可以收起，并记住收起状态 ([#58](https://github.com/sunerpy/winer/issues/58)) ([d500e4f](https://github.com/sunerpy/winer/commit/d500e4f3aabafa494287df6794a8a44bdb2dd52e))

## [0.0.24](https://github.com/sunerpy/winer/compare/v0.0.23...v0.0.24) (2026-11-22)


### 问题修复

* 修复客户端返回占位列表时，自动禁用或选人跳过可用英雄的问题 ([#56](https://github.com/sunerpy/winer/issues/56)) ([20fed9c](https://github.com/sunerpy/winer/commit/20fed9ce8b94178dab5f5b7c97df1cb7d5c24813))
* 修复自动禁用或锁定后，客户端动作仍未完成却显示成功的问题 ([#56](https://github.com/sunerpy/winer/issues/56)) ([20fed9c](https://github.com/sunerpy/winer/commit/20fed9ce8b94178dab5f5b7c97df1cb7d5c24813))

## [0.0.23](https://github.com/sunerpy/winer/compare/v0.0.22...v0.0.23) (2026-11-18)


### 问题修复

* winer 刚连上客户端、还没读到游戏模式信息时，只在部分模式开启的自动选择和自动禁用英雄也能按模式生效 ([#54](https://github.com/sunerpy/winer/issues/54)) ([f191373](https://github.com/sunerpy/winer/commit/f191373c9ea8fdf4df6e0cd267d8e6bb14ebe3f7))
* 修复排位中「自动禁用英雄」不生效：轮到禁用时改按客户端当时允许禁用的英雄来禁，不再沿用规划阶段取到的列表 ([#54](https://github.com/sunerpy/winer/issues/54)) ([f191373](https://github.com/sunerpy/winer/commit/f191373c9ea8fdf4df6e0cd267d8e6bb14ebe3f7))

## [0.0.22](https://github.com/sunerpy/winer/compare/v0.0.21...v0.0.22) (2026-11-15)


### 新功能

* 战绩页可以查询其他腾讯大区的玩家：输入完整的 名称#编号 会自动找到玩家所在的大区，同一账号在几个大区都有号时可一键切换 ([#52](https://github.com/sunerpy/winer/issues/52)) ([6be8bba](https://github.com/sunerpy/winer/commit/6be8bbaed4984e5555970d3caf53c9ba98c7c30c))

## [0.0.21](https://github.com/sunerpy/winer/compare/v0.0.20...v0.0.21) (2026-11-14)


### 新功能

* 近期战力改为参考最近 50 场对局（原 20 场），越早的对局权重降得更慢，并按新抽样重新标定评分 ([#50](https://github.com/sunerpy/winer/issues/50)) ([aeddeab](https://github.com/sunerpy/winer/commit/aeddeab52c2ebebe1803a91706dbcc5f49e3bd94))

## [0.0.20](https://github.com/sunerpy/winer/compare/v0.0.19...v0.0.20) (2026-11-06)


### 新功能

* 在线语录可以查看和编辑：分档浏览、搜索，逐句修改、删除和添加；改过的语录标「已修改」，移除前会先确认 ([#46](https://github.com/sunerpy/winer/issues/46)) ([711dea6](https://github.com/sunerpy/winer/commit/711dea6140ef5bb6ccb5e3100f461fcca6f31526))
* 选人快捷语独立成「快捷语」页（Ctrl+8），与反击页分开；反击的两个快捷键改名为「反击发到队伍」「反击发到全体」 ([#46](https://github.com/sunerpy/winer/issues/46)) ([711dea6](https://github.com/sunerpy/winer/commit/711dea6140ef5bb6ccb5e3100f461fcca6f31526))
* 选人时交换英雄可自动发消息：向队友发起交换时自动发出第一条快捷语，交换成功后自动道谢；两个开关默认关闭，感谢语可自定义 ([#46](https://github.com/sunerpy/winer/issues/46)) ([711dea6](https://github.com/sunerpy/winer/commit/711dea6140ef5bb6ccb5e3100f461fcca6f31526))

## [0.0.19](https://github.com/sunerpy/winer/compare/v0.0.18...v0.0.19) (2026-11-03)


### 新功能

* 「反击」页（新菜单，Ctrl+7）：按快捷键随机发一句你自己写的反击语句，选人时发到选人聊天，打开「在游戏里输入」后可输入游戏的队伍或全体聊天，两次发送至少间隔 3 秒；还没有可发的语句时页面会提示 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))
* 反击可以使用开源的祖安语录（在线语录）：下载前要确认，下载后要自己打开才会使用，文件按 SHA-256 校验，可随时移除 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))
* 设置 › 关于新增 QQ 交流群「winer交流群」（群号 1109319256），可一键加入或复制群号 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))
* 选人快捷语：英雄选择中点对局页队友旁的菜单，把填好楼层和英雄的一句话发到选人聊天，例如「5L大佬，小弟想玩下龙王，给您磕一个了」；也可以先在客户端对队友点「交换」，再按「发给交换的队友」快捷键发出 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))


### 问题修复

* 从 WeGame 启动的游戏收不到 winer 输入的文字：游戏以管理员身份运行时会丢弃权限较低程序的按键；现在输入前先检查权限，不够时在动态里说明，并在连接客户端时请求一次以管理员身份重启 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))
* 游戏中按快捷键没有反应：游戏在前台时 Windows 的系统快捷键传不到 winer，现在游戏进行中改由键盘钩子接收你设置的组合键，只接手这几个组合键，其他按键原样交给游戏 ([#43](https://github.com/sunerpy/winer/issues/43)) ([7186cdb](https://github.com/sunerpy/winer/commit/7186cdbcf578ccbc3e134616d0808bef3985e886))

## [0.0.18](https://github.com/sunerpy/winer/compare/v0.0.17...v0.0.18) (2026-11-01)


### Features

* claim waiting rewards in one click, and reset the icon and border ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))
* list the rewards the client holds for you on the Tools page, oldest first, each with what it contains and when it was granted ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))
* only claim a reward that offers a choice as you tick it; winer never picks for you ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))
* optionally claim when winer connects and after each game, behind a switch that is off by default, and never while queueing, in champ select or in a game ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))
* put back the default profile icon or the plain border in one click, each with an undo ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))


### Bug Fixes

* keep winer's item sets within what the client takes, so the automatic build import no longer fails with HTTP 413 (Content length is too large): at most 20 of winer's own sets and under 60 KB in all, its oldest dropped first and never yours ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))
* say the item-set list is full when the client still refuses it, instead of showing the HTTP error ([#40](https://github.com/sunerpy/winer/issues/40)) ([4854fad](https://github.com/sunerpy/winer/commit/4854fad89b23b5f5f3fef0caa8ab67e6dca2daa8))

## [0.0.17](https://github.com/sunerpy/winer/compare/v0.0.16...v0.0.17) (2026-10-25)


### Features

* send the champ-select callout as one message by default ([#37](https://github.com/sunerpy/winer/issues/37)) ([9fc1f21](https://github.com/sunerpy/winer/commit/9fc1f210fbe58c3b51a6549235171757353a04ce))

## [0.0.16](https://github.com/sunerpy/winer/compare/v0.0.15...v0.0.16) (2026-10-16)


### Bug Fixes

* read history game by game while the match-history server is busy ([#34](https://github.com/sunerpy/winer/issues/34)) ([42da955](https://github.com/sunerpy/winer/commit/42da9558a36fd4e3f07284bc1b78bde38dde32da))

## [0.0.15](https://github.com/sunerpy/winer/compare/v0.0.14...v0.0.15) (2026-10-11)


### Bug Fixes

* read history past a busy server and delay the champ-select callout ([#31](https://github.com/sunerpy/winer/issues/31)) ([98035e5](https://github.com/sunerpy/winer/commit/98035e5423ac6856bf56119e056c6b1cd746d70f))

## [0.0.14](https://github.com/sunerpy/winer/compare/v0.0.13...v0.0.14) (2026-10-07)


### Bug Fixes

* remove external implementation references ([#29](https://github.com/sunerpy/winer/issues/29)) ([7cb6d4f](https://github.com/sunerpy/winer/commit/7cb6d4f6f9aa53eaf23b2f517db459c608eb515b))

## [0.0.13](https://github.com/sunerpy/winer/compare/v0.0.12...v0.0.13) (2026-10-07)


### Bug Fixes

* keep callouts, bench swaps and history views reliable ([#27](https://github.com/sunerpy/winer/issues/27)) ([5ace97e](https://github.com/sunerpy/winer/commit/5ace97e321e42e72b6b9725616fc92781f5afa4e))

## [0.0.12](https://github.com/sunerpy/winer/compare/v0.0.11...v0.0.12) (2026-10-07)


### Bug Fixes

* accept matches reliably and keep callouts in seat order ([#25](https://github.com/sunerpy/winer/issues/25)) ([c61a003](https://github.com/sunerpy/winer/commit/c61a00361861a91cbc4170c253dc012864e09243))

## [0.0.11](https://github.com/sunerpy/winer/compare/v0.0.10...v0.0.11) (2026-10-07)


### Features

* diagnostics, player notes, premade hints and pick suggestions ([#20](https://github.com/sunerpy/winer/issues/20)) ([7d4e90f](https://github.com/sunerpy/winer/commit/7d4e90f66a81cb0999fffec82d4c4202c9d1d8e9))

## [0.0.10](https://github.com/sunerpy/winer/compare/v0.0.9...v0.0.10) (2026-10-07)


### Bug Fixes

* keep passive updater windows fully invisible ([#22](https://github.com/sunerpy/winer/issues/22)) ([cae5e68](https://github.com/sunerpy/winer/commit/cae5e68428d32555eb7f9547c898228d6493ea41))

## [0.0.9](https://github.com/sunerpy/winer/compare/v0.0.8...v0.0.9) (2026-10-07)


### Bug Fixes

* hide the updater installer before its first frame ([#19](https://github.com/sunerpy/winer/issues/19)) ([7cae57a](https://github.com/sunerpy/winer/commit/7cae57a2a85c3124b52fee32cfc6e7e77ab77af1))

## [0.0.8](https://github.com/sunerpy/winer/compare/v0.0.7...v0.0.8) (2026-10-07)


### Bug Fixes

* keep callouts readable and Windows updates silent ([#17](https://github.com/sunerpy/winer/issues/17)) ([584b0a9](https://github.com/sunerpy/winer/commit/584b0a9099039029edf6f6887b5f03b7a49f1b6c))

## [0.0.7](https://github.com/sunerpy/winer/compare/v0.0.6...v0.0.7) (2026-10-06)


### Bug Fixes

* read each rotating mode's own games for its form ([#15](https://github.com/sunerpy/winer/issues/15)) ([866ffe7](https://github.com/sunerpy/winer/commit/866ffe78a8077acb8f01d5e375647b0ad408cd46))

## [0.0.6](https://github.com/sunerpy/winer/compare/v0.0.5...v0.0.6) (2026-10-06)


### Bug Fixes

* wait for an idle client however long, read the mode's own games only ([#13](https://github.com/sunerpy/winer/issues/13)) ([9baa6e7](https://github.com/sunerpy/winer/commit/9baa6e7325f90d9b46f6cae0f85e2e1ee57bdbe6))

## [0.0.5](https://github.com/sunerpy/winer/compare/v0.0.4...v0.0.5) (2026-10-06)


### Features

* game-score strength, client restart once settled, safer callout ([#10](https://github.com/sunerpy/winer/issues/10)) ([16c4019](https://github.com/sunerpy/winer/commit/16c4019213d866988a293eceef3d0ed859062cb7))

## [0.0.4](https://github.com/sunerpy/winer/compare/v0.0.3...v0.0.4) (2026-10-06)


### Features

* builds, in-client history, callout shortcut and storage limits ([#6](https://github.com/sunerpy/winer/issues/6)) ([224b1a8](https://github.com/sunerpy/winer/commit/224b1a847449db4c9c94c9e87ef31cfe208ae686))

## [0.0.3](https://github.com/sunerpy/winer/compare/v0.0.2...v0.0.3) (2026-10-06)


### Bug Fixes

* ask for admin rights to link the loader, and name callout seats ([#4](https://github.com/sunerpy/winer/issues/4)) ([d8daafd](https://github.com/sunerpy/winer/commit/d8daafde4cb64b2960dd7b4b9afa5ad829415192))

## [0.0.2](https://github.com/sunerpy/winer/compare/v0.0.1...v0.0.2) (2026-10-05)


### Features

* set up the in-client features by itself and sign the callout ([#2](https://github.com/sunerpy/winer/issues/2)) ([f38adfa](https://github.com/sunerpy/winer/commit/f38adfa9b19648be3be7a3df097578f498f2dfaa))

## 0.0.1 (2026-10-05)

首个公开版本。

### Features

- 对局分析：选人与对局中逐行列出每位玩家的段位、近期战绩和最近对局，红蓝方、开黑标记，点玩家进入战绩。
- 评级：默认峡谷五档，另有峡谷八档（S+ 到 F）、马系宇宙、赛马与峡谷食物链和自定义档位；毒舌称号与评语；评价依据写在设置和文档里。
- 战绩：分页浏览全部战绩，按模式筛选，MVP/SVP 与成就徽章（多杀、超神、一血、各项最多、逃兵），记分板含单局评分与评级。
- 自动化：自动接受、按分路选用与禁用、开局喊话（首行带红蓝方）、对局结束返回房间、大乱斗心愿英雄自动换，每项可按模式限定。
- 客户端增强：Pengu Loader 插件把队友战绩、评级和称号写进选人界面，备选席英雄点击即换。
- 安装：PowerShell 一行命令或 NSIS 安装包，带 SHA256SUMS 和构建证明；应用内一键更新。
