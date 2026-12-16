import type { Language } from "@winer/shared";

const STRINGS = {
  title: ["队友战绩", "Teammates"],
  loading: ["正在读取战绩", "Loading stats"],
  hidden: ["隐藏的玩家", "Hidden player"],
  failed: ["战绩读取失败", "Stats unavailable"],
  unranked: ["未定级", "Unranked"],
  collapse: ["收起", "Collapse"],
  expand: ["展开", "Expand"],
  blue: ["蓝色方", "Blue side"],
  red: ["红色方", "Red side"],
  // Social: friends' games, the lobby, premade parties.
  inGame: ["游戏中", "In game"],
  winRate: ["胜率", "Win rate"],
  score: ["战力", "Form"],
  noGames: ["近期没有对局", "No recent games"],
  // In the client's own panel or in winer's window, as the history panel's option says.
  open: ["查看战绩", "Show their history"],
  lobby: ["房间成员", "Lobby"],
  premade: ["开黑", "Party"],
  premadeInferred: ["疑似开黑", "Likely party"],
  // Champ select's line, as pills: the recent form, or once a seat has a champion the player's
  // games with it and their mastery level of it.
  recentPill: ["近{n}场 {rate}", "Last {n} {rate}"],
  pickGames: ["本英雄 {games}场", "This champ {games}"],
  pickNone: ["本英雄 近{n}场未用", "This champ: none in {n}"],
  masteryLevel: ["熟练 {level}级", "Mastery {level}"],
  // The experimental WeGame source's career with the champion, in the pick's place: WeGame counts
  // no ARAM (the owner's check, 2026-12-11), which the card says.
  careerLabel: ["WeGame生涯", "WeGame career"],
  careerGames: ["{label} {games}场", "{label} {games}"],
  masteryZero: ["熟练 0", "Mastery 0"],
  // The kind of game a recent form is read within, after its count: `近20场大乱斗里`.
  familyRift: ["峡谷", " Rift"],
  familyAram: ["大乱斗", " ARAM"],
  familyArena: ["斗魂竞技场", " Arena"],
  // On their own, for the kinds the plugin cannot name: a rotating mode, every kind together.
  familyOther: ["本模式", "This mode"],
  familyAll: ["所有模式", "All modes"],
  // The player's card beside their line: what the line has no room for.
  cardScore: ["战力 {score}", "Form {score}"],
  cardRecent: ["近{n}场胜率", "Last {n} win rate"],
  cardKdaSub: ["近 {n} 场平均", "Over the last {n}"],
  cardPick: ["本英雄", "This champion"],
  // The champion's tile: its count under five games; under the figure, the window the games were
  // counted within, then the games, each starting with the space that goes between the two, if any.
  cardPickGame: ["{games}场", "{games} game"],
  cardPickGames: ["{games}场", "{games} games"],
  cardPickWithin: ["近{n}场{mode}里", "Last {n}{mode}:"],
  cardPickFew: ["只玩了{games}场 · {wins}胜{losses}负", " only {games} · {wins}W {losses}L"],
  cardPickSome: [" {games} 场 · {wins}胜{losses}负", " {games} games · {wins}W {losses}L"],
  cardPickNone: ["没玩过", " none"],
  // The card's WeGame tile under its figure: two whole lines of at most about 118px at 11px (the
  // tile's text), shown alike pinned or not; `|` parts a reason's two lines.
  cardCareerScope: ["不含大乱斗 {games}场", "No ARAM: {games}"],
  cardCareerRecord: ["{wins}胜{losses}负", "{wins}W {losses}L"],
  careerWhy_loading: ["读取中", "Loading"],
  careerWhy_hidden: ["对方隐藏了战绩", "Record hidden"],
  careerWhy_notFound: ["WeGame 里搜不到此人", "No such player|on WeGame"],
  careerWhy_ambiguous: ["WeGame 里有重名", "Name not unique|on WeGame"],
  careerWhy_overBudget: ["本局查询已达上限", "This game's lookups|ran out"],
  careerWhy_failed: ["读取失败", "Not read"],
  careerWhy_loggedOut: [
    "未登录 WeGame|去 winer 的对局页登录",
    "Not logged in|see winer's Live page",
  ],
  careerWhy_expired: [
    "登录已失效|去 winer 的对局页重新登录",
    "Login expired|see winer's Live page",
  ],
  careerWhy_paused: ["WeGame 要求验证|暂停中", "Human check asked|paused"],
  careerWhy_incompatible: ["WeGame 接口有变化|本次运行已停用", "API changed|off this run"],
  cardMastery: ["熟练度", "Mastery"],
  cardMasteryLevel: ["{level}级", "Level {level}"],
  masteryHintNever: ["这个号还没用这个英雄得过熟练度", "No mastery with this champion yet"],
  cardNote: ["备注：{text}", "Note: {text}"],
  cardOpen: ["点击查看完整战绩", "Click for their full history"],
  // The card's controls (card.ts): its pin, and once pinned its close.
  cardPin: ["固定卡片", "Pin the card"],
  cardUnpin: ["取消固定", "Unpin"],
  cardClose: ["关闭", "Close"],
  rankedRecord: [
    "{queue} {rank} · {games} 场，胜率 {rate}",
    "{queue} {rank}: {games} games, {rate} won",
  ],
  rankedQueue: ["{queue} {rank}", "{queue} {rank}"],
  rankLine: ["段位 {rank}", "Rank {rank}"],
  solo: ["单双排", "Solo/Duo"],
  flex: ["灵活组排", "Flex"],
  // The user's own note on a player, from winer (玩家标记): its mark, or 备注 for text alone.
  note: ["备注", "Note"],
  noteAce: ["大神", "Ace"],
  noteReliable: ["靠谱", "Reliable"],
  noteWeak: ["带不动", "Can't carry"],
  noteToxic: ["喷子", "Toxic"],
  noteTroll: ["演员", "Troll"],
  // The panel of the teammates the user marked, at champ select's top right; never an enemy.
  marksTitle: ["本局有你标记过的队友", "Teammates you marked"],
  marksFloor: ["{n}楼", "#{n}"],
  marksFold: ["收起或展开", "Fold or unfold"],
  marksClose: ["本局不再显示", "Hide for this champ select"],
  // A marked player's card: what the user wrote, nothing more.
  cardMarked: ["你标记过：", "You marked:"],
  // The home page while 隐藏首页推广 is on.
  homeHidden: [
    "首页推广已按 winer 的“隐藏首页推广”选项隐藏。",
    "Home-page promotions are hidden by winer's “Hide home-page promotions” option.",
  ],
  homeShow: ["暂时显示", "Show for now"],
  homeShowHint: ["客户端重启后恢复隐藏", "Hidden again when the client restarts"],
  // The history panel: a player's latest games over the client page.
  historyTitle: ["最近战绩", "Recent games"],
  historyLoading: ["正在读取最近的对局", "Reading recent games"],
  historyFailed: ["没有读到最近的对局", "Recent games unavailable"],
  historyOffline: ["winer 没有连上客户端，读不到战绩", "winer is not connected to the client"],
  historyInvalid: ["无法查询这名玩家的战绩", "This player's games cannot be looked up"],
  historyBusy: [
    "winer 正在读取其他玩家的战绩，请稍后再试",
    "winer is still reading other games; try again shortly",
  ],
  historyServerBusy: [
    "腾讯战绩服务器繁忙，暂时读不到，稍后再试",
    "The match-history server is busy; try again in a while",
  ],
  historyTimeout: ["winer 没有及时回应", "winer did not answer in time"],
  historyRetry: ["重试", "Retry"],
  historyClose: ["关闭", "Close"],
  historyInWiner: ["在 winer 中查看完整战绩", "Full history in winer"],
  victory: ["胜", "Win"],
  defeat: ["负", "Loss"],
  remake: ["重开", "Remake"],
  otherMode: ["其他模式", "Other mode"],
  /** Arena's finish; `{n}` is the place. */
  placement: ["第 {n} 名", "#{n}"],
  // The runes panel in champ select.
  loadoutTitle: ["符文与召唤师技能", "Runes and spells"],
  loadoutNow: ["当前", "Now"],
  loadoutNoPage: ["还没读到符文页", "Rune page not read yet"],
  loadoutIsMine: ["= 我的方案", "= my setup"],
  loadoutIsRecommended: ["= 推荐", "= recommended"],
  loadoutChanged: ["其他", "other"],
  loadoutRecommended: ["推荐", "Recommended"],
  loadoutTencent: ["腾讯 101", "Tencent 101"],
  loadoutFromClient: ["客户端推荐", "the client's pages"],
  loadoutLoading: ["正在读取推荐", "Reading the recommendation"],
  loadoutNothing: ["这个模式没有推荐", "No recommendation for this mode"],
  loadoutFailed: ["没有读到推荐", "Recommendation unavailable"],
  loadoutOff: ["推荐没有打开", "The recommendation is off"],
  loadoutPick: ["选用", "picked"],
  loadoutApply: ["应用", "Apply"],
  loadoutMine: ["我的方案", "My setup"],
  loadoutMineNone: ["未保存，锁定后用推荐", "none saved: the recommendation goes up"],
  loadoutMineNoneKeep: ["未保存，锁定后不自动更换", "none saved: nothing goes up at lock-in"],
  loadoutMineNoneOff: ["未保存", "none saved"],
  loadoutMineItemCount: ["出装 {n} 件", "Items: {n}"],
  // What a setup is for (`排位 · 打野`), by `Mode`.
  mode_ranked: ["排位", "Ranked"],
  mode_normal: ["匹配", "Normal"],
  mode_aram: ["极地大乱斗", "ARAM"],
  mode_hextech: ["海克斯大乱斗", "Hextech ARAM"],
  mode_arena: ["斗魂竞技场", "Arena"],
  mode_other: ["其他模式", "Other modes"],
  loadoutSave: ["保存为我的方案", "Save as my setup"],
  loadoutUpdate: ["更新我的方案", "Update my setup"],
  loadoutRestore: ["恢复推荐", "Back to recommended"],
  loadoutWorking: ["正在设置…", "Working…"],
  loadoutSaved: ["已保存为我的方案", "Saved as your setup"],
  loadoutApplied: ["已应用", "Applied"],
  // A recommended page or pair of spells just put up; `{button}` is loadoutUpdate or loadoutSave.
  loadoutKeepRunes: [
    "已换上推荐的这页符文。以后都用它？点「{button}」。",
    "The recommended rune page is on. Use it from now on? Press {button}.",
  ],
  loadoutKeepSpells: [
    "已换上推荐的这两个召唤师技能。以后都用它？点「{button}」。",
    "The recommended summoner spells are on. Use them from now on? Press {button}.",
  ],
  loadoutRestored: ["已恢复推荐", "Back to the recommendation"],
  loadoutRestoredParts: ["已恢复推荐的{what}", "Back to the recommended {what}"],
  loadoutRestoredItemsLeft: [
    "已恢复推荐的{what}；装备方案没有改动：{why}",
    "Back to the recommended {what}; the item sets are as they were: {why}",
  ],
  loadoutRestoredOnlyItemsLeft: [
    "已恢复推荐；装备方案没有改动：{why}",
    "Back to the recommendation; the item sets are as they were: {why}",
  ],
  // What a request put up, listed: `符文、召唤师技能和出装`.
  loadoutWhatRunes: ["符文", "runes"],
  loadoutWhatSpells: ["召唤师技能", "spells"],
  loadoutWhatItems: ["出装", "items"],
  loadoutWhatSep: ["、", ", "],
  loadoutWhatAnd: ["和", " and "],
  loadoutItemsLeftBuildsOff: ["配装推荐已关闭", "the build panel is off"],
  loadoutItemsLeftNoItemSets: ["这个模式不写入装备方案", "no item set is written in this mode"],
  loadoutItemsLeftNoBuild: ["没有拿到推荐出装", "no recommended build came back"],
  loadoutNoRoom: [
    "没有空位放 winer 的符文页：删掉一页符文页后再试",
    "No room for winer's rune page: delete a page and try again",
  ],
  loadoutStale: ["选人已经变化，请再点一次", "Champ select changed; click again"],
  loadoutBusy: ["winer 正在设置上一项，请稍后再点", "winer is still on the last one; try again"],
  loadoutOffline: ["winer 没有连上客户端", "winer is not connected to the client"],
  loadoutTimeout: ["winer 没有及时回应", "winer did not answer in time"],
  loadoutFailedAction: ["没有成功", "It did not work"],
  // Hextech ARAM: no rune page, its augments and items instead.
  loadoutSpells: ["召唤师技能", "Summoner spells"],
  loadoutAugments: ["强化符文评级", "Augment tiers"],
  loadoutTaken: ["选取", "taken"],
  loadoutTier: ["级", "tier"],
  rarity_silver: ["白银", "Silver"],
  rarity_gold: ["黄金", "Gold"],
  rarity_prismatic: ["棱彩", "Prismatic"],
  loadoutItems: ["推荐出装", "Items"],
  loadoutWriteItemSet: ["写入装备方案", "Write the item set"],
  loadoutItemSetWritten: [
    "已写入装备方案，游戏内商店里能找到",
    "Item set written: the in-game shop lists it",
  ],
  loadoutItemSetsFull: [
    "装备方案放满了：在客户端里删掉一些后再试",
    "The item sets are full: delete some in the client and try again",
  ],
  loadoutNoRoomItemSetsFull: [
    "没有空位放 winer 的符文页，出装也没有写入：装备方案放满了，在客户端里删掉一些后再试",
    "No room for winer's rune page, and the items did not go up: the item sets are full; delete some in the client and try again",
  ],
  loadoutAppliedItemSetsFull: [
    "已应用，但出装没有写入：装备方案放满了，在客户端里删掉一些后再试",
    "Applied, but the items did not go up: the item sets are full; delete some in the client and try again",
  ],
} as const;

export function text(language: Language, key: keyof typeof STRINGS): string {
  return STRINGS[key][language === "en" ? 1 : 0];
}

/** A message with its `{name}` slots filled. */
export function textWith(
  language: Language,
  key: keyof typeof STRINGS,
  params: Record<string, string | number>,
): string {
  return text(language, key).replace(/\{(\w+)\}/g, (slot, name: string) =>
    name in params ? String(params[name]) : slot,
  );
}
