# winer 发布镜像运维

GitHub Release 是发布源。只有 `release.yml` 成功公开正式版后，才调用 `mirror-r2.yml` 同步到 Cloudflare R2。镜像失败会让同步作业报错，GitHub 上已公开的版本仍可安装。补发只重读公开资产，不重新打包、签名或修改发布。

## 启用

1. 准备专用 R2 存储桶，绑定自定义域名 `download.firlab.app`，确认 HTTPS 可用。该域名对外提供只读下载，桶里只放公开文件。关闭不使用的开发域名。不要在下载域名上重写正文或将错误响应改成 HTML 成功页。
2. 给此桶单独创建一对 [R2 S3 访问凭据](https://developers.cloudflare.com/r2/api/tokens/)，权限选 **Object Read & Write**，范围只选这个桶。不要使用通用 Cloudflare API 令牌、全账户权限、个人 AWS 配置或发布签名凭据。此工作流只读写对象，不负责建桶、改 DNS 或清缓存。
3. 在 GitHub Actions 设置三个独立的仓库 Secrets，分别为 `R2_ACCOUNT_ID`、`R2_ACCESS_KEY_ID` 和 `R2_SECRET_ACCESS_KEY`。仓库变量 `WINER_R2_BUCKET` 填纯桶名。最后再设置该变量，留空时自动同步会跳过，手动运行会明确报错。轮换凭据时先验证新凭据能完成同版补发，再撤销旧凭据。
4. 在桶的 [CORS 策略](https://developers.cloudflare.com/r2/buckets/cors/) 中允许文档站读取。CORS 控制浏览器跨域读取，不能代替写权限控制。

```json
[
  {
    "AllowedOrigins": ["https://firlab.app"],
    "AllowedMethods": ["GET", "HEAD"]
  }
]
```

为 `/winer/latest.json` 和 `/winer/install.ps1` 配置 **Bypass cache**。源对象写入 `Cache-Control: no-store, max-age=0`。版本目录内的文件可长期缓存，源对象写入 `public, max-age=31536000, immutable`。不要缓存 404。首次切换域名、调整 CORS 或修正错误的缓存规则后，对受影响的 URL 做一次缓存清理，再从公网核查。

## 内容与验证

在受保护的 `main` 上运行。工作流只从工作流提交取校验工具与应用配置，GitHub 权限限于读取内容和构建证明，R2 凭据只传给最后一步。自动同步还会校验标签解引用后的提交与发布提交一致。

- 版本目录示例为 `https://download.firlab.app/winer/v0.0.30/`。保留 `winer_0.0.30_x64-setup.exe`、`winer_0.0.30_x64-setup.exe.sig`、`install.ps1`、`latest.json`、`SHA256SUMS` 五个原件。逐件核对 GitHub 的文件名、上传状态、大小和 SHA-256。校验 `SHA256SUMS` 的 release.yml 构建证明，并按发布脚本的固定顺序验证其余四件的摘要。最后使用 Tauri 配置中的公钥和 minisign 验证安装包。
- 稳定入口 `https://download.firlab.app/winer/latest.json` 从原清单派生，保留版本、日期、说明和签名，仅把 `windows-x86_64` 和 `windows-x86_64-nsis` 的两个 URL 指向该版本目录下同一个安装包，顶层增加安装包的 `sha256`。这份派生 JSON 不在原版校验清单和 GitHub 构建证明的覆盖范围内。更新签名保护的是安装包字节，原始清单仍然指向 GitHub。
- `https://download.firlab.app/winer/install.ps1` 是最新版脚本的原样副本。**v0.0.30 及以前的脚本只归档**，首次同步 v0.0.30 时该稳定脚本入口可以不存在。后续正式版必须含镜像地址和 `WINER_DOWNLOAD_SOURCE` 才会更新稳定入口。

每个版本文件写完都从 R2 读回验证。已存在且相同的文件可复用，允许只修正相同字节的响应头，内容不同时立即中止。工作流对自动同步和手动补发共用一个并发组，写入使用 [R2 条件请求](https://developers.cloudflare.com/r2/api/s3/api/) 防止另一个写入者的结果被覆盖。ETag 仅用于并发控制，文件完整性以实际字节校验。

## 补发与排障

在 Actions 选择 **Mirror published release to R2**，从 `main` 运行，输入已发布的正式版标签。也可以运行以下命令。

```bash
gh workflow run mirror-r2.yml --repo sunerpy/winer --ref main -f tag_name=v0.0.30
```

原来的 **Release** 手动入口只用于重建草稿。补发不依赖上一轮的临时构建产物。旧标签只补版本目录，不回退最新入口。写稳定脚本前和发布清单前都检查 GitHub 最新版的标签与发布 ID，并拒绝覆盖镜像里更高的版本。稳定清单最后写入，两次写入并非同一事务。若中途失败，已验证的版本文件或新脚本可能已经存在，修复原因后重跑最新正式版即可。遇到 412 时先核对 GitHub 最新版，禁止移除写入前提强行覆盖。

验收时从自定义域名读取清单，确认两个平台 URL、安装包摘要、签名和 GitHub 源一致。用 `Origin: https://firlab.app` 分别发 GET 与 HEAD 核对 CORS 和缓存头。工作流回读的是存储桶，不能替代公网域名验收。若需要停用，清空 `WINER_R2_BUCKET` 可以停止后续自动同步，已发布的 URL 和对象仍保留。镜像异常时可让安装脚本使用 `WINER_DOWNLOAD_SOURCE=github`。

本地验证无需真实存储桶、发布密钥或联网。

```bash
python3 -B .github/scripts/test_mirror_r2.py
actionlint .github/workflows/{ci,release,mirror-r2}.yml
```
