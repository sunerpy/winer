# winer-stats：winer 的统计服务器

winer 的发布版运行时会发送使用统计（`crates/telemetry`、`app/src-tauri/src/telemetry.rs`）。这个目录是接收它的服务器：一个 Rust 写的单文件程序
`winer-stats`，前面放 Caddy（服务器上已经有 nginx 时用 nginx，见「已有 nginx 时」），数据存在 SQLite 里。它是一个
独立的 Cargo workspace，winer 自己的构建不编译它；CI 的 `server` 任务检查它。

下面的域名 `stats.example.com`（接收上报）和 `admin.example.com`（后台）都是例子，换成你已经 ICP 备案的域名的子域名。
统计服务器的正式地址在发布时写入（仓库 secret `TELEMETRY_ENDPOINT`）。

## 它做什么，不做什么

- 收：`POST /v1/beat`，winer 的上报，七个字段（安装 ID、事件、winer 版本、Windows 版本号、两种界面语言、是否连着客户端），
  见 `crates/telemetry`。
- 存：`devices`（每台一行，含累计心跳次数）和 `device_days`（每台每天一行：那天的 winer 版本、Windows 版本号和省份），
  都在设备最后一次出现 180 天后删除；
  `online_samples`（每 10 分钟的在线人数）、`daily_stats`（每日汇总）和 `rejects`（拒绝原因计数）不含安装 ID，长期保留。
- **不存 IP。** 客户端的地址只从 Caddy（或 nginx）写的 `X-Winer-Client-IP` 头读，只在内存里用于限流，最多 10 分钟；
  用离线 IP 库推算出省份（境外只到国家）后就丢掉。数据库、备份、日志和错误响应里都没有 IP，`tests/privacy.rs` 和
  `scripts/privacy-check.sh` 检查这一点。Caddy 也不写访问日志（`deploy/Caddyfile` 没有 `log` 指令），nginx 同样不写
  （`deploy/winer-stats.nginx.conf`）。
- 后台只读：看板、CSV 导出，只有一个写操作：按用户发来的完整安装 ID 删除那台设备的全部记录。

## 能挡住什么，挡不住什么

- 编进 winer.exe 的地址和本版本密钥一定能被取出来（`strings`、调试器、本机 HTTPS 抓包代理）。GitHub secrets 只让它们
  不出现在公开仓库、fork 和本地构建里，防不住逆向。服务器把每个请求都当成不可信的。
- 每个版本的密钥不同（`HMAC-SHA256(master, "winer-telemetry/v1/" + 版本号)`），请求体里的版本号必须和签名用的版本一致，
  所以漏出去的 0.0.28 密钥只能冒充 0.0.28。时间戳 ±5 分钟、nonce 只能用一次、严格的格式、限流、可疑标记和按版本隔离
  能压小伪造的影响，但挡不住有人用取出的密钥编造新设备。
- 限流（内存里，按 IP 的都不超过 10 分钟；IPv6 地址按它的 /64 前缀算一个）：每个 IP 每 10 分钟 300 次；每个 IP 每 10 分钟 20 个新安装 ID，超出的照样
  写入但记为可疑（看板默认不算）；每个安装 ID 每小时最多 6 次 `start`，离上一次不到 5 分钟的 `beat` 丢弃。
- 后台：argon2id 密码加 TOTP 两步验证，会话 Cookie `HttpOnly; Secure; SameSite=Strict`，12 小时过期；连续失败 5 次
  锁定登录 15 分钟。同一时间只核对一次登录（每次 argon2id 要 19 MiB 内存），同时到的其他登录不核对，直接回 429。锁定对所有人生效（服务器不记 IP，没法只锁一个地址），所以公网后台最好再加 IP 白名单，或者只用 SSH 隧道。

## 安装（阿里云 ECS，中国内地）

需要：一台 Linux 服务器（2 核 2G 足够，systemd 239 及以上）、已备案域名的两个子域名解析到它、Caddy 2 或已有的 nginx、
Rust（只在构建的机器上）。服务以系统用户 `winer-stats` 运行；systemd 单元按 systemd 239 和 cgroup v1 写（阿里云 Linux 3），
没有用 `LoadCredential=`（systemd 247 才有）和 `DynamicUser=`。
安全组只开 TCP 443；用 SSH 的话，22 只对你自己的 IP 开。

1. 构建并复制二进制文件：

   ```bash
   cd server && cargo build --release --locked
   scp target/release/winer-stats ecs:/usr/local/bin/winer-stats
   ```

2. 在服务器上建用户、放配置和密钥。密钥文件归 `root:winer-stats`、权限 0640，只有 root 和这个服务能读；目录 0750：

   ```bash
   sudo useradd --system --no-create-home --home-dir /nonexistent --shell /sbin/nologin winer-stats
   sudo install -d -m 0750 -o root -g winer-stats /etc/winer-stats
   sudo install -m 0644 deploy/config.toml /etc/winer-stats/config.toml
   # master：和仓库 secret TELEMETRY_MASTER_KEY 是同一个值。在服务器上生成，不要打印到聊天或日志里。
   sudo sh -c 'umask 077; openssl rand -hex 32 > /etc/winer-stats/master.key'
   sudo chown root:winer-stats /etc/winer-stats/master.key && sudo chmod 0640 /etc/winer-stats/master.key
   ```

3. 第一次设置后台密码和 TOTP：

   ```bash
   # 输入密码（至少 12 个字符），把输出的 argon2id 哈希存起来
   winer-stats hash-password | sudo tee /etc/winer-stats/admin.argon2 >/dev/null
   # 生成 TOTP 密钥写进文件，终端里只显示一次 otpauth:// 地址，用手机上的验证器（例如 Google Authenticator）录入
   sudo winer-stats totp-secret /etc/winer-stats/admin.totp
   sudo chown root:winer-stats /etc/winer-stats/admin.argon2 /etc/winer-stats/admin.totp
   sudo chmod 0640 /etc/winer-stats/admin.argon2 /etc/winer-stats/admin.totp
   ```

   换密码：重新运行 `hash-password` 覆盖 `admin.argon2`，然后 `systemctl restart winer-stats`（所有会话随之失效）。

4. IP 库（ip2region，约 11 MB）：

   ```bash
   sudo deploy/fetch-ip2region.sh /usr/local/share/winer-stats/ip2region_v4.xdb
   ```

   它从 `deploy/ip2region.lock` 记下的提交下载 `data/ip2region_v4.xdb`，大小和 git blob id 不符就拒收。第一次下载时把
   文件的 SHA-256 写进 `ip2region.lock`，之后每次下载都要和它一致；写进去后把这个文件提交到仓库。没有 IP 库时服务器照常
   运行，只是地区全部为空，启动时记一条警告。

5. systemd 和 Caddy：

   ```bash
   sudo install -m 0644 deploy/winer-stats.service /etc/systemd/system/winer-stats.service
   sudo systemd-analyze verify /etc/systemd/system/winer-stats.service   # 不能有 Unknown lvalue
   sudo systemctl daemon-reload && sudo systemctl enable --now winer-stats
   # 把 deploy/Caddyfile 里的两个域名换成你的，放到 /etc/caddy/Caddyfile
   sudo systemctl reload caddy
   ```

6. 上线前的检查，然后才设置仓库 secret：

   ```bash
   curl -sf http://127.0.0.1:8080/healthz          # ok
   python3 scripts/send-test.py --endpoint https://stats.example.com \
     --master-file /etc/winer-stats/master.key --version 0.0.28   # 204 和测试设备的安装 ID
   ```

   在后台找到这台测试设备，用完整安装 ID 删掉（或者用 `scripts/admin-delete.py`，见「已有 nginx 时」）。确认无误后，
   在你自己的电脑上设置两个仓库 secret（`gh secret set TELEMETRY_MASTER_KEY`、`gh secret set TELEMETRY_ENDPOINT`，
   值为 `https://stats.example.com`）；下一个发布版就开始发送。两个都没有时，发布版不发送；只有一个时，发布直接失败。

## 已有 nginx 时（本机部署方式）

服务器上已经有 nginx 占着 80 和 443 时，Caddy 拿不到这两个端口，就由 nginx 做 TLS 前端，代替上面第 5 步里的 Caddy，其余
步骤不变。作者的 ECS 就是这样：nginx 1.30，443 的 `default_server` 是已有的站点，证书由 acme.sh 用 HTTP-01 的 webroot
`/var/www/acme-challenge` 签发。这种方式下安全组除了 TCP 443 还要放开 TCP 80：HTTP-01 的签发和以后每次续期都从 80
端口取验证文件，关掉 80 证书就续不了期。`deploy/winer-stats.nginx.conf` 做的是 `deploy/Caddyfile` 做的事（文件里是作者
的两个域名，换成你的），`tests/deploy_files.rs` 逐条检查：

- 80 端口（两个域名）：只有 `/.well-known/acme-challenge/` 从 webroot 读，其余 301 到 https。
- `stats.onethinker.top`：只有 `location = /v1/beat` 转给 `127.0.0.1:8080`，其他路径由 nginx 直接回 404（`/healthz`
  也到不了服务器）；请求体最大 2k，和 winer 上报的上限一样。
- `admin.onethinker.top`：全部转给 `127.0.0.1:8081`。
- 三个 server 块都不写访问日志和错误日志（`access_log off;`、`error_log /dev/null;`；nginx 的错误日志每行都带
  `client: <IP>`）。
- 客户端地址只经 `X-Winer-Client-IP` 交给服务器，取自 `$remote_addr`，即 TLS 连接的对端（ECS 前面没有别的代理）；
  客户端自己发的 `X-Forwarded-For`、`X-Real-IP`、`Forwarded` 都清空（值为空时 nginx 不发这个头）。`proxy_set_header`
  只在本层一条都没有时才继承上一层，所以每个转发的 location 自己写全这四条。
- 没有 `default_server`，也只听 IPv4：已有站点的默认站点不变，别的域名的请求到不了 winer-stats。

`$remote_addr` 只有在 nginx 没有用 realip 模块改写它时才是连接的对端：装之前
`nginx -T 2>/dev/null | grep -n -E 'real_ip|proxy_protocol'` 应该没有输出，有输出就停下（否则客户端自己发的
`X-Forwarded-For` 就能决定限流和省份用的地址）。

证书要先签发，完整的文件才能通过 `nginx -t`，所以先装只有 80 端口那一块的 `deploy/winer-stats.http-only.nginx.conf`：

```bash
# 1. 80 端口那一块，供签发证书
sudo install -m 0644 deploy/winer-stats.http-only.nginx.conf /etc/nginx/conf.d/winer-stats.conf
sudo nginx -t && sudo systemctl reload nginx
# 2. 用已有的 acme.sh 签发两个域名的一张证书，装到 nginx 读的位置；续期后它自己 reload
sudo /root/.acme.sh/acme.sh --issue -d stats.onethinker.top -d admin.onethinker.top \
  -w /var/www/acme-challenge --keylength ec-256
sudo install -d -m 0700 /etc/nginx/certs/winer-stats
sudo /root/.acme.sh/acme.sh --install-cert -d stats.onethinker.top --ecc \
  --key-file /etc/nginx/certs/winer-stats/privkey.pem \
  --fullchain-file /etc/nginx/certs/winer-stats/fullchain.pem \
  --reloadcmd "nginx -t && systemctl reload nginx"
# 3. 完整的文件；nginx -t 不通过就换回第 1 步的文件，不要 reload
sudo install -m 0644 deploy/winer-stats.nginx.conf /etc/nginx/conf.d/winer-stats.conf
sudo nginx -t && sudo systemctl reload nginx
```

服务起来以后，在服务器上走一遍真实的路径。三个脚本都只用 Python 3.6 以上或 bash 自带的东西：

```bash
# 部署前先记下两个访问日志的行数（作者服务器上 nginx 写的两个访问日志）
wc -l /var/log/nginx/access.log /etc/nginx/logs/access.log

# 在你自己的电脑上：经 nginx 到两个域名的请求都带上标记 winer-deploy-check（网址和 User-Agent 里各一次）。
# nginx 自带的日志格式（combined、main）不记域名，扫描靠这个标记认出它们
curl -s -o /dev/null -w '%{http_code}\n' -A winer-deploy-check 'https://stats.onethinker.top/?winer-deploy-check'       # 404
curl -s -o /dev/null -w '%{http_code}\n' -A winer-deploy-check 'https://admin.onethinker.top/login?winer-deploy-check'  # 200

# 同一个签名请求发两次：第一次 204，第二次 409（重放被拒），退出码才是 0
id=$(cat /proc/sys/kernel/random/uuid)
python3 scripts/send-test.py --endpoint https://stats.onethinker.top \
  --master-file /etc/winer-stats/master.key --version 0.0.28 --id "$id" --repeat

# 测试设备还在的时候扫描：它的 devices 和 device_days 两行是真实流量写进磁盘的东西，删掉以后再扫就查不到了。
# 先等 61 秒：拒绝计数（这里的 409）在内存里，每 60 秒写进数据库一次（src/lib.rs 的 spawn_jobs）。
# 在数据库、WAL、备份和 winer-stats 的 journal 里找这些地址，在两个访问日志新增的行里找这两个域名、/v1/beat 和标记
sleep 61
sudo scripts/prod-privacy-scan.sh --nginx-before <access.log 的行数> <logs/access.log 的行数> \
  $(hostname -I) <公网 IP> ${SSH_CLIENT%% *}

# 用后台密码（文件里只有这一行）和当前的 TOTP 验证码登录，删掉这台测试设备，再确认设备列表里没有它
python3 scripts/admin-delete.py --password-file <密码文件> --totp-file /etc/winer-stats/admin.totp "$id"

# 删除之后再扫一次，参数不变：仍然应该是 clean
sudo scripts/prod-privacy-scan.sh --nginx-before <access.log 的行数> <logs/access.log 的行数> \
  $(hostname -I) <公网 IP> ${SSH_CLIENT%% *}
```

- `send-test.py --repeat`：第二次发的是完全相同的请求（同一个安装 ID、时间戳、nonce 和请求体）。退出码 0 = 204 然后
  409；1 = 别的回答（第一次不是 204 时不再发第二次）；2 = 没有回答（连不上、超时、回答之前连接就断了）或参数不对
  （`--id` 必须是小写的 UUID v4）。
- `admin-delete.py`：按 RFC 6238（HMAC-SHA1、30 秒、6 位）算验证码，登录、从看板取 CSRF token、删除、按安装 ID 的前
  8 位查设备列表，最后退出登录。不打印密码、验证码、Cookie 和 token。服务器每个验证码只收一次，同一个 30 秒里不要连跑
  两次（第二次登录会失败，并算进连续失败的次数）。退出码 0 = 删了而且列表里没有了；1 = 登录被拒、删除没有回 204 或者
  还在列表里；2 = 参数、文件或连接的问题（连不上、超时、回答之前连接就断了）。
- `prod-privacy-scan.sh`：只打印 `HIT <文件>`、`ERROR <文件>` 和 `clean`，从不打印地址；有任何 HIT 或 ERROR 就退出 1，
  干净才是 0。访问日志新增的行里出现两个域名、`/v1/beat` 或 `winer-deploy-check` 都算 HIT；日志格式里没有 `$host`
  时只有后两个认得出来，所以自己发的检查请求都要带标记。没有 `stats.db`、读不了的文件、journalctl 失败，以及比部署前的行数还短的访问日志（中间轮转过，行数对不上
  了）都算 ERROR，要人工看。

## 后台

`https://admin.example.com/`，或者不开公网入口，只用 SSH 隧道：

```bash
ssh -L 8081:127.0.0.1:8081 ecs   # 然后打开 http://127.0.0.1:8081/
```

看板：注册设备、在线、日活、周活、月活、今日新增，近 24 小时在线，每日日活和新增，版本、Windows 版本、地区和语言分布，
被拒绝的请求（按原因计数），服务器自己的状态，设备列表（安装 ID 只显示前 8 位）和 CSV 导出。

### 按安装 ID 删除

收到一台电脑完整的安装 ID 后（在那台电脑的 `%APPDATA%\app.winer.desktop\telemetry.json` 里）：在后台最下面输入**完整的** 36 位安装 ID，点删除。
它删除这台设备在 `devices` 和 `device_days` 里的全部记录；每日汇总里不含安装 ID，不受影响。注意：winer 的发送停不下来，
那台电脑下一次心跳时会以同一个安装 ID 重新出现；用户要的是删除过去的记录，这一点在回复里说明。

## 每天 03:00（北京时间）

写入前一天的汇总，删除 180 天没出现的设备和它们的每日记录，用 `VACUUM INTO` 备份到 `/var/lib/winer-stats/backups/`，
保留最新 7 份。手动运行一次：

```bash
sudo systemctl stop winer-stats
sudo -u winer-stats winer-stats daily --config /etc/winer-stats/config.toml   # 以服务的用户运行，新文件就归它
sudo systemctl start winer-stats
```

### 从备份恢复

```bash
sudo systemctl stop winer-stats
sudo -u winer-stats cp /var/lib/winer-stats/backups/winer-stats-2027-01-22.db /var/lib/winer-stats/stats.db
sudo rm -f /var/lib/winer-stats/stats.db-wal /var/lib/winer-stats/stats.db-shm
sudo systemctl start winer-stats
```

（数据库和备份在 `/var/lib/winer-stats`，归 `winer-stats`，0700。）

## 隔离一个版本

某个版本的密钥被滥用时，把版本号加进 `config.toml` 的 `quarantine`，重启服务。这个版本的上报照样回 204，但不再写入，
只在「被拒绝的请求」里按「隔离的版本」计数。已经写入的数据不变。

## 换密钥（master 泄露时）

master 只可能从 GitHub 或这台服务器泄露。换法：新旧两代同时接受，各自只签自己的版本，等旧版本没人用了再下线旧的。

1. 生成新 master：`sudo sh -c 'umask 077; openssl rand -hex 32 > /etc/winer-stats/master-k2.key'`。
2. 定下第一个用新 master 发布的版本，例如 0.0.31。`config.toml` 里旧的 `[[keys]]` 加 `until = "0.0.30"`（用它发布的
   最后一个版本），再加一段 `[[keys]]`：`label = "k2"`、`file = "master-k2.key"`、`from = "0.0.31"`。版本号按数字逐段
   比较。这样泄露的旧 master 只能冒充 0.0.30 及以前的版本，冒充 0.0.31 以后的请求一律 401。`winer-stats.service` 加
   新 master 文件 `/etc/winer-stats/master-k2.key` 和 `master.key` 一样归 `root:winer-stats`、0640；然后重启服务。
3. `.github/workflows/release.yml` 的派生步骤（「Derive the per-release statistics key」）把 `TELEMETRY_KEY_LABEL`
   设为 `k2`，即派生 `winer-telemetry/v1/k2/<版本号>`；把仓库 secret `TELEMETRY_MASTER_KEY` 换成新值。之后发布的版本
   用新 master。
4. 旧版本在看板上没人用了，删掉旧的 `[[keys]]` 和 `master.key`。旧 master 泄露期间伪造的数据
   只会落在 `until` 以内的旧版本上，可以先用 `quarantine` 隔离那些版本。

## 回滚

- 停服务器：`systemctl stop winer-stats`。winer 照常运行，发送失败就丢掉。
- 不让新版本发送：删掉两个仓库 secret，下一个发布版就是不发送的版本。已经发布的版本会继续发往原地址，直到这里隔离
  它的版本或者关掉服务器。

## 开发

```bash
cd server
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
scripts/privacy-check.sh    # 真实二进制、Python 签名的请求、日常任务和备份，再在数据库、备份和日志里找测试 IP
```

`tests/deploy_files.rs` 检查部署用的文件：两个 nginx 文件的每条规则；用 bash 对一棵临时目录跑
`scripts/prod-privacy-scan.sh`，埋了地址和没埋各一遍；在回环地址上起真实的二进制，跑 `send-test.py --repeat` 和
`admin-delete.py`；再用 python3 跑 `scripts/test_admin_delete.py`（RFC 6238 的 SHA-1 测试向量）。机器上没有 bash 或
python3 时，对应的测试打印一行说明后跳过。

测试不用真实的 IP 库：`ip2region::build` 按一张已知的表现场生成一个很小的 xdb。
