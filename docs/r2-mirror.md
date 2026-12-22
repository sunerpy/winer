# winer 的 R2 分发

仓库变量 `WINER_R2_BUCKET` 设置后，正式版的 `latest.json` 把安装包指向 `https://download.firlab.app/winer/vX.Y.Z/`
（FirLab 的下载域名，由 Cloudflare R2 提供）。GitHub 上已发布的 Release 不可变，它的 `latest.json` 在草稿阶段就定稿，
所以 R2 上的文件必须在公开发布之前写好、核对好。0.0.30 及更早的已安装副本也读这份清单：它们从 GitHub 读取版本清单，
再从 `download.firlab.app` 下载安装包（tauri-plugin-updater 2.10.1 下载清单里写的地址，用内置公钥校验签名，不比较
主机名）。

变量为空时，清单仍指向 GitHub，`preflight` 给出警告，R2 相关的作业全部跳过。

## 发布顺序

`release.yml` 在同一次运行里依次执行：

1. **preflight**：「Resolve the installer origin」读 `WINER_R2_BUCKET` 和是否预发布，输出 `download_origin`。变量为空时
   为 `github` 并警告；不是合法桶名时失败；预发布为 `github`；其余为 `r2`。
2. **bundle**：不变，不接触任何 R2 凭据。
3. **updater**：`tauri-release.py updater-json --url-base <来源>/vX.Y.Z --with-sha256` 生成 `latest.json`。r2 模式下两个
   平台的 URL 都是 `https://download.firlab.app/winer/vX.Y.Z/winer_X.Y.Z_x64-setup.exe`，顶层 `sha256` 是安装包的摘要。
   `mirror_r2.py check-manifest` 在生成 `SHA256SUMS` 和构建证明之前检查清单，错的清单不会进入证明。随后照旧生成
   `SHA256SUMS`、构建证明、上传到草稿并核对；五个文件作为 artifact `release-files` 保留 3 天。
4. **r2-stage**（只在 r2 模式运行，环境 `release`）：第一步检查桶名和三个凭据是否存在，缺任何一个就在写入之前失败。
   然后在不带凭据的步骤里确认标签仍指向发布提交，核对五个文件的集合、`SHA256SUMS` 的每一行、清单指向 R2 且 `sha256`
   等于安装包摘要、更新签名和 `SHA256SUMS` 的构建证明。只有最后一步带凭据：只写 `winer/vX.Y.Z/` 下的五个对象，
   `Cache-Control: no-store, max-age=0`；新对象带 `If-None-Match: *`，已有对象只在 GitHub 的 REST 标签接口仍返回 404
   （草稿）时用 `If-Match` 覆盖；每个对象写完都读回比对。这一步从不写 `winer/latest.json` 和 `winer/install.ps1`。
5. **publish-release**：r2 模式下必须等 r2-stage 成功。`mirror_r2.py gate` 不需要凭据，由清单内容驱动：清单指向 R2 时，
   经公网逐个读取五个版本目录 URL（不跟随重定向，限制大小），字节与 `SHA256SUMS` 一致才继续；清单指向 GitHub 时只读
   R2 的稳定入口 `https://download.firlab.app/winer/latest.json`（同样不跟随重定向、限制大小），它返回 404 或写的正是
   这个版本才继续，否则失败并提示按「回退」第 2 步删除桶里的 `winer/latest.json` 和 `winer/install.ps1`：0.0.30 之后的
   副本先读 R2，把 R2 给出的「没有更新」当作最终结果，R2 上留着的旧清单会让它们看不到这次发布。读不到时（网络错误、
   5xx、重定向）也失败，宁可不发布。GitHub 上的资产由下一步核对；混合来源或其他主机一律失败。之后才翻转草稿、标为最新版。
6. **r2-promote**：调用 `mirror-r2.yml`。它从已发布的 GitHub Release 下载五个资产并核对 GitHub 摘要、`SHA256SUMS`、
   构建证明和签名，然后在唯一带凭据的步骤里依次把版本目录用同样的字节改写为 `public, max-age=31536000, immutable`，
   写 `winer/install.ps1`，最后写 `winer/latest.json`（已发布 `latest.json` 的逐字节副本）。写稳定入口前都确认 GitHub
   最新版仍是这个标签、发布 ID 未变，且 R2 上没有更高的版本。

r2-stage 或 gate 失败时草稿保持未发布，`releases/latest` 仍是上一版，任何已安装的副本都读不到新清单。r2-promote 失败时
运行变红，GitHub 上的发布已经完整，0.0.30 及更早的副本从已经核对过的版本目录更新；0.0.30 之后的副本仍读 R2 上旧的
稳定清单，在补发之前认为已是最新。

## 开关和凭据

- `WINER_R2_BUCKET`（仓库变量，值为 `winer-releases`）是开关，最后设置。
- `R2_ACCOUNT_ID`、`R2_ACCESS_KEY_ID`、`R2_SECRET_ACCESS_KEY` 是环境 `release`（只允许 `main`）的 secret，不是仓库
  secret。它们只进 r2-stage 的「Stage this version's directory on R2」和 `mirror-r2.yml` 的「Make the version immutable
  and move the stable URLs if still current」两个步骤，`mirror_r2.py` 调用 `gh` 等子进程时会从环境里去掉它们。
  `test_mirror_r2.py` 检查这一点，也检查没有任何工作流使用 `secrets: inherit`。可复用工作流里的环境 secret 由被调用的
  作业声明 `environment` 来取得，调用方仍要按名字传入（[GitHub 文档](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows)）。
- 设置、修改或移除变量和这三个 secret 都由仓库所有者决定。不要在日志、笔记、提交或对话里打印它们的值。

当前令牌：

- 名称 `winer-release-r2-20261222`，Cloudflare 账户令牌（Account API token，在 R2 › Account Details › API Tokens 管理）。
- 权限 **Object Read & Write**，只作用于桶 `winer-releases`。读权限用于读回核对和条件写入。
- 到期时间 **2027-03-21T16:00:00Z**（北京时间 2027-03-22 00:00，90 天）。不设 IP 过滤：GitHub 托管的 runner 没有固定出口地址。
- S3 凭据由令牌得出：Access Key ID 是令牌 ID，Secret Access Key 是令牌值的 SHA-256 十六进制。

令牌到期后 r2-stage 失败，草稿保持未发布，不会发出坏版本。到期前两周轮换：

1. 在 Cloudflare 控制台按同样的权限、范围和 90 天有效期新建令牌，名称带上日期。
2. 用 `gh secret set R2_ACCESS_KEY_ID --env release --repo sunerpy/winer` 和 `R2_SECRET_ACCESS_KEY` 写入新值（从标准输入
   读，不放进命令行）。账户 ID 不变。
3. 运行 `gh workflow run mirror-r2.yml --repo sunerpy/winer --ref main -f tag_name=<当前最新版>`。同字节的对象不会再写，
   这一步证明新凭据能认证和读取；写权限在下一次 r2-stage 才得到证明。
4. 在控制台撤销旧令牌，并更新本文和 `AGENTS.md` 里的令牌名称和到期时间。

## 桶和域名

- 桶 `winer-releases` 绑定自定义域名 `download.firlab.app`，关闭 r2.dev。桶里只放公开文件。下载域名上不要重写正文，
  不要把错误响应改成 HTML 成功页，不要缓存 404。
- CORS 只允许 `https://firlab.app` 的 GET 和 HEAD，供 FirLab 下载页读取 `winer/latest.json`：

```json
[
  {
    "AllowedOrigins": ["https://firlab.app"],
    "AllowedMethods": ["GET", "HEAD"]
  }
]
```

- 缓存必须遵守源站的 `Cache-Control`：暂存时是 `no-store`，发布后是 `immutable`。不要给 `/winer/v*` 配置覆盖源站
  缓存头的规则（例如 Cache Everything）：重建草稿时边缘可能留下旧字节，客户端验签失败，而且验签失败不会回退。
  `winer/latest.json` 和 `winer/install.ps1` 写入时带 `no-store`。
- **永远不要删除版本目录**，也不要设置会让 `winer/` 下对象过期的生命周期规则：已发布的 `latest.json` 不可变，会一直
  指向它们。

## 信任

应用内更新用 winer 内置的 minisign 公钥校验安装包签名，R2 或 GitHub 上的字节被替换都只会验签失败、什么都不装。
一行安装命令不同：`WINER_DOWNLOAD_SOURCE` 为默认的 `auto` 时，`install.ps1`、`SHA256SUMS` 和安装包都来自 R2，
所以经 HTTPS 提供的这个桶就是它的信任锚，和 `github` 模式下 GitHub 的地位相同。能写这个桶的人可以替换 `winer/install.ps1`，因此令牌只授权一个桶、只放在
只允许 `main` 的环境里、只进两个步骤、90 天到期，并且可以在控制台随时撤销。

FirLab 下载页（firlab 仓库的 `download.ts`）读取 R2 上的 `winer/latest.json`，要求有 `sha256` 字段且安装包 URL 等于 R2
路径，否则改链 GitHub。修改清单格式时要同步修改那边。

## 重跑和补发

- r2-stage 或 gate 失败：修好原因后，在 3 天的 artifact 保留期内运行 `gh run rerun <run-id> --failed --repo sunerpy/winer`，
  字节不变，不重新构建。超过保留期就重建草稿：`gh workflow run release.yml --repo sunerpy/winer --ref main -f tag_name=vX.Y.Z`，
  它产生新的字节，r2-stage 因为该标签在 REST 接口仍返回 404 而用 `If-Match` 覆盖上次暂存的对象。
- r2-promote 失败：`gh workflow run mirror-r2.yml --repo sunerpy/winer --ref main -f tag_name=vX.Y.Z`，可以重复运行。
  两次写入不是同一个事务：中途失败时，新的 `install.ps1` 可能配着旧的 `latest.json`，这个脚本运行时读 `latest.json`，
  仍只会安装旧版本。遇到 412 时先核对 GitHub 最新版，不要去掉写入前提强行覆盖。
- 补发历史版本（例如 v0.0.30）也用 `mirror-r2.yml`：它只写版本目录，不回退稳定入口。指向 GitHub 的旧清单在 R2 的
  稳定入口里改写为 R2 地址并补上 `sha256`；指向 R2 的清单原样复制。0.0.30 及以前的 `install.ps1` 只归档，不写入稳定
  入口。

## 回退

1. 删除仓库变量 `WINER_R2_BUCKET`（`gh variable delete WINER_R2_BUCKET --repo sunerpy/winer`，由所有者决定）。三个 secret
   可以保留。下一次发布或重建的草稿重新指向 GitHub，r2-stage 和 r2-promote 跳过。
2. 在 R2 控制台删除两个稳定入口 `winer/latest.json` 和 `winer/install.ps1`。不删的话，0.0.30 之后的副本会一直读到 R2 上
   旧的清单并认为已是最新。删除后这两个地址返回 404，客户端、一行安装命令和 FirLab 下载页都改用 GitHub。
   发布流程强制这一步：清单指向 GitHub 时，gate 要求 R2 的 `winer/latest.json` 返回 404 或写的正是这个版本，否则草稿
   不发布；删除后用 `gh run rerun <run-id> --failed --repo sunerpy/winer` 重跑。
3. 不要删除版本目录。已经发布、指向 R2 的清单不可变，只要其中一个仍是 GitHub 的最新版，0.0.30 及更早的副本就从
   R2 下载。要让它们立刻不再依赖 R2，关掉开关后再发一个版本。
4. 需要立即切断写权限时，在控制台撤销令牌。

`download.firlab.app` 故障期间，0.0.30 及更早的副本仍能从 GitHub 读到新版本，但下载安装包失败，直到 R2 恢复或一个指向
GitHub 的版本发布；手动从 GitHub Releases 下载或用 `WINER_DOWNLOAD_SOURCE=github` 运行安装脚本一直可用。

## 发布后的验收

- GitHub 的 `releases/latest/download/latest.json` 两个平台都指向 R2，`sha256` 等于安装包摘要。
- R2 的 `winer/latest.json` 与它逐字节相同，`winer/install.ps1` 与 GitHub 资产相同。
- 版本目录的对象是 `immutable`，两个稳定入口是 `no-store`。
- 用 `Origin: https://firlab.app` 分别发 GET 和 HEAD，核对 CORS。工作流读回的是存储桶，gate 读的是公网域名，两者都不
  替代发布后的这一步。

## 本地验证

不需要真实的存储桶、发布密钥或网络：

```bash
python3 -B .github/scripts/test_mirror_r2.py
python3 -B .github/scripts/test_tauri_release.py
pwsh -NoProfile -NonInteractive -File scripts/test-install.ps1
actionlint .github/workflows/{ci,release,mirror-r2}.yml
```
