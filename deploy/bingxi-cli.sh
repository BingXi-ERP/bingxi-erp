#!/bin/bash
# 秉羲 ERP 系统管理 CLI

VERSION_FILE="/opt/bingxi-erp/VERSION"
BACKUP_DIR="/opt/bingxi-erp/backups"
SERVICE_NAME="bingxi-backend"
BINGXI_CLI_PATH="${BINGXI_CLI_PATH:-/usr/local/bin/bingxi}"
BINGXI_RELEASE_API="${BINGXI_CLI_BASE_URL:-https://api.github.com/repos/BingXi-ERP/bingxi-erp/releases/latest}"
BINGXI_RELEASE_BASE="${BINGXI_RELEASE_BASE:-https://github.com/BingXi-ERP/bingxi-erp/releases/download}"

# V15 P2 25.2-B 修复：CLI 操作日志持久化
# 原因：之前 CLI 所有操作仅输出到终端，无任何审计记录；
# 运维排查问题时无法回溯谁在何时执行了更新/回滚等关键操作。
# 仅直接命令模式启用（交互菜单复用 exec 递归调用，参数非空同样生效）。
CLI_LOG="/var/log/bingxi-cli.log"
if [ -n "${1:-}" ]; then
    exec > >(tee -a "$CLI_LOG") 2>&1
fi

# V15 P2 25.2-C 修复：CLI 危险操作权限校验
# 原因：之前 CLI 依赖 sudo 隐式提权，若环境无 sudo 或已失去权限，
# 操作会静默失败（systemctl 错误被吞），用户误以为成功。
require_root() {
    if [ "$(id -u)" -ne 0 ]; then
        if ! sudo -n true 2>/dev/null; then
            echo "错误：更新/回滚/数据库迁移需要 root 权限，请使用 root 或 sudo 执行" >&2
            exit 1
        fi
    fi
}

# V15 P2 25.2-D 修复：CLI 危险操作二次确认
# 原因：回滚会覆盖当前后端/前端，update 会拉取覆盖线上版本，
# 之前无确认直接执行，误触操作会中断服务。
confirm_action() {
    local desc=$1
    read -p "确认${desc}？此操作会修改线上服务 (y/N): " ans
    if [ "$ans" != "y" ] && [ "$ans" != "Y" ]; then
        echo "已取消"
        exit 1
    fi
}

# V15 P2 25.3-C 修复：版本号格式校验
# 原因：GitHub API 返回异常（如 HTML 错误页/限流信息）时 grep 到任意字符串
# 会被当作 tag_name，导致拼接出错误的下载 URL。
# 预期格式：vYYYY.M.D.HHMM（与 Release/TAG 命名规范一致）
valid_tag_format() {
    local tag=$1
    echo "$tag" | grep -qE '^v[0-9]{4}\.[0-9]+\.[0-9]+\.[0-9]{4}$'
}

MIRRORS=(
    "https://ghp.ci/"
    "https://gh-proxy.com/"
    "https://ghproxy.net/"
    "https://github.moeyy.xyz/"
    "https://mirror.ghproxy.com/"
    ""
)

self_update() {
    if [ "$(id -u)" -ne 0 ] && ! sudo -n true 2>/dev/null; then
        echo "错误：self-update 需要 root 权限，请使用 root 或 sudo" >&2
        return 1
    fi

    local meta tmpdir tag version asset sha_asset api_url latest latest_sha current_sha
    tmpdir="$(mktemp -d)"
    trap 'rm -rf "$tmpdir"' RETURN

    meta="$tmpdir/latest.json"
    api_url="$BINGXI_RELEASE_API"
    case "$api_url" in
      file://*) api_url="${api_url%/}/index.json" ;;
    esac
    if ! curl -sSL --connect-timeout 10 --max-time 30 "$api_url" -o "$meta"; then
        echo "错误：无法获取最新版本信息" >&2
        return 1
    fi
    tag="$(grep -o '"tag_name": *"[^"]*"' "$meta" | head -1 | cut -d'"' -f4)"
    if ! printf '%s' "$tag" | grep -qE '^v[0-9]{4}\.[0-9]+\.[0-9]+\.[0-9]{4}$'; then
        echo "错误：版本号格式异常: '$tag'" >&2
        return 1
    fi
    version="${tag#v}"
    asset="bingxi-cli-${version}.sh"
    sha_asset="${asset}.sha256"

    if ! curl -sSL --connect-timeout 10 --max-time 60 "${BINGXI_RELEASE_BASE}/${tag}/${asset}" -o "$tmpdir/$asset"; then
        echo "错误：下载 CLI 资产失败: $asset" >&2
        return 1
    fi
    if ! curl -sSL --connect-timeout 10 --max-time 30 "${BINGXI_RELEASE_BASE}/${tag}/${sha_asset}" -o "$tmpdir/$sha_asset"; then
        echo "错误：下载 CLI 校验资产失败: $sha_asset" >&2
        return 1
    fi
    if ! ( cd "$tmpdir" && sha256sum -c "$sha_asset" ); then
        echo "错误：CLI 资产 SHA-256 校验失败，保留旧版本" >&2
        return 1
    fi

    latest="$(sha256sum "$tmpdir/$asset" | awk '{print $1}')"
    current_sha="$(sha256sum "$BINGXI_CLI_PATH" 2>/dev/null | awk '{print $1}' || true)"
    if [ "$latest" = "$current_sha" ]; then
        echo "已是最新版本: $version"
        return 0
    fi

    cp "$tmpdir/$asset" "$tmpdir/bingxi.new"
    chmod +x "$tmpdir/bingxi.new"
    if ! mv -f "$tmpdir/bingxi.new" "$BINGXI_CLI_PATH"; then
        echo "错误：替换 CLI 失败，保留旧版本" >&2
        return 1
    fi
    echo "CLI 已更新到版本: $version"
}

show_menu() {
    local ver=$(cat "$VERSION_FILE" 2>/dev/null || echo "unknown")
    echo ""
    echo "=========================================="
    echo "  秉羲 ERP 系统管理工具 v${ver}"
    echo "=========================================="
    echo ""
    echo "  [1] 启动服务        [6] 更新系统"
    echo "  [2] 停止服务        [7] 回滚版本"
    echo "  [3] 重启服务        [8] 数据库迁移"
    echo "  [4] 查看状态        [9] 健康检查"
    echo "  [5] 查看日志        [0] 查看版本"
    echo "  [u] CLI 自更新"
    echo ""
    echo "  [q] 退出"
    echo ""
    echo "=========================================="
}

download_with_mirror() {
    local url=$1
    local output=$2
    for MIRROR in "${MIRRORS[@]}"; do
        local full_url="${MIRROR}${url}"
        if curl --http1.1 --ipv4 -L -C - --retry 3 --retry-delay 2 --connect-timeout 8 --max-time 1800 -o "$output" "$full_url" 2>/dev/null; then
            return 0
        fi
    done
    return 1
}

case "$1" in
    1|start)
        sudo systemctl start $SERVICE_NAME
        sudo systemctl start nginx
        echo "服务已启动"
        ;;
    2|stop)
        sudo systemctl stop $SERVICE_NAME
        sudo systemctl stop nginx
        echo "服务已停止"
        ;;
    3|restart)
        sudo systemctl restart $SERVICE_NAME
        sudo systemctl restart nginx
        echo "服务已重启"
        ;;
    4|status)
        echo "--- 后端服务 ---"
        sudo systemctl status $SERVICE_NAME --no-pager | head -8
        echo ""
        echo "--- Nginx 服务 ---"
        sudo systemctl status nginx --no-pager | head -5
        ;;
    5|logs)
        sudo journalctl -u $SERVICE_NAME -f --no-pager
        ;;
    6|update)
        # V15 P2 25.2-C/D：危险操作权限校验 + 二次确认
        require_root
        confirm_action "执行更新"
        echo "开始更新..."
        
        # 检查是否有本地更新包
        LOCAL_UPDATE="/tmp/bingxi-erp-update.tar.gz"
        if [ -f "$LOCAL_UPDATE" ]; then
            echo "发现本地更新包: $LOCAL_UPDATE"
            echo "正在解压..."
            cd /tmp
            tar -xzf bingxi-erp-update.tar.gz
            cd bingxi-erp
            bash deploy/deploy.sh
            rm -rf /tmp/bingxi-erp /tmp/bingxi-erp-update.tar.gz
            echo "更新完成"
            exit 0
        fi
        
        # 尝试从GitHub下载更新包
        UPDATE_PACKAGE="/tmp/bingxi-erp-update.tar.gz"
        
        # 获取最新版本号
        VERSION_URL="https://api.github.com/repos/BingXi-ERP/bingxi-erp/releases/latest"
        VERSION_MIRRORS=(
            "https://ghp.ci/"
            "https://gh-proxy.com/"
            ""
        )
        
        version_success=false
        for MIRROR in "${VERSION_MIRRORS[@]}"; do
            full_url="${MIRROR}${VERSION_URL}"
            echo "尝试获取版本信息: $full_url"
            VERSION_INFO=$(curl -sSL --connect-timeout 10 --max-time 30 "$full_url" 2>/dev/null)
            if [ -n "$VERSION_INFO" ]; then
                TAG_NAME=$(echo "$VERSION_INFO" | grep -o '"tag_name": *"[^"]*"' | head -1 | cut -d'"' -f4)
                if [ -n "$TAG_NAME" ]; then
                    version_success=true
                    echo "最新版本: $TAG_NAME"
                    break
                fi
            fi
        done
        
        if [ "$version_success" != true ]; then
            echo "无法获取最新版本信息"
            echo "请手动更新："
            echo "  1. 从 https://github.com/BingXi-ERP/bingxi-erp/releases 下载最新发布包"
            echo "  2. 上传到服务器 /tmp/bingxi-erp-update.tar.gz"
            echo "  3. 再次运行 bingxi update"
            exit 1
        fi

        # V15 P2 25.3-C 修复：校验版本号格式（防 GitHub API 异常/限流返回伪 tag）
        if ! valid_tag_format "$TAG_NAME"; then
            echo "错误：获取到的版本号格式异常: '$TAG_NAME'（预期 vYYYY.M.D.HHMM）"
            echo "GitHub API 可能被限流或返回了错误内容，请稍后重试"
            exit 1
        fi

        # V15 P2 25.3-D 修复：升级前版本回退检查
        # 原因：之前无任何版本比较，从 GitHub 拉取到旧 tag 时会直接覆盖当前
        # 更新版本，造成无感知回退；本检查在目标版本不高于当前版本时要求确认。
        CURRENT_VER=$(cat "$VERSION_FILE" 2>/dev/null || echo "unknown")
        NEW_VER="${TAG_NAME#v}"
        if [ "$CURRENT_VER" != "unknown" ] && [ -n "$CURRENT_VER" ]; then
            NEWER_VER=$(printf '%s\n' "$CURRENT_VER" "$NEW_VER" | sort -V | tail -1)
            if [ "$NEWER_VER" = "$CURRENT_VER" ]; then
                echo "警告：目标版本 ($NEW_VER) 不高于当前版本 ($CURRENT_VER)，继续将执行回退或重复更新。"
                read -p "是否仍要继续？(y/N): " downgrade_ok
                if [ "$downgrade_ok" != "y" ] && [ "$downgrade_ok" != "Y" ]; then
                    echo "已取消更新"
                    exit 0
                fi
            fi
        fi
        
        # 下载发布包
        DOWNLOAD_URL="https://github.com/BingXi-ERP/bingxi-erp/releases/download/${TAG_NAME}/release-${TAG_NAME#v}.tar.gz"
        DOWNLOAD_MIRRORS=(
            "https://ghp.ci/"
            "https://gh-proxy.com/"
            "https://ghproxy.net/"
            "https://github.moeyy.xyz/"
            "https://mirror.ghproxy.com/"
            ""
        )
        
        download_success=false
        for MIRROR in "${DOWNLOAD_MIRRORS[@]}"; do
            full_url="${MIRROR}${DOWNLOAD_URL}"
            echo "尝试下载: $full_url"
            if curl --http1.1 --ipv4 -L -C - --retry 3 --retry-delay 2 --connect-timeout 10 --max-time 300 -o "$UPDATE_PACKAGE" "$full_url" 2>/dev/null; then
                if [ -s "$UPDATE_PACKAGE" ]; then
                    download_success=true
                    echo "下载成功"
                    break
                fi
            fi
            echo "下载失败，尝试下一个..."
        done
        
        if [ "$download_success" = true ]; then
            echo "正在解压..."
            cd /tmp
            tar -xzf bingxi-erp-update.tar.gz
            cd bingxi-erp
            bash deploy/deploy.sh
            rm -rf /tmp/bingxi-erp /tmp/bingxi-erp-update.tar.gz
            echo "更新完成"
        else
            echo "更新包下载失败"
            echo "请手动更新："
            echo "  1. 从 https://github.com/BingXi-ERP/bingxi-erp/releases 下载最新发布包"
            echo "  2. 上传到服务器 /tmp/bingxi-erp-update.tar.gz"
            echo "  3. 再次运行 bingxi update"
            exit 1
        fi
        ;;
    7|rollback)
        # V15 P2 25.2-C/D：危险操作权限校验 + 二次确认
        require_root
        confirm_action "执行回滚"
        if [ -d "$BACKUP_DIR" ]; then
            LATEST_BACKUP=$(ls -t "$BACKUP_DIR" | head -1)
            if [ -n "$LATEST_BACKUP" ]; then
                echo "回滚到: $LATEST_BACKUP"
                sudo systemctl stop $SERVICE_NAME
                sudo cp -r "$BACKUP_DIR/$LATEST_BACKUP/backend/"* /opt/bingxi-erp/backend/
                sudo systemctl start $SERVICE_NAME
                # V15 P2 25.4-N 修复：CLI 回滚后验证服务健康
                sleep 3
                if curl -s http://127.0.0.1:8082/health 2>/dev/null | grep -q '"status":"healthy"'; then
                    echo "回滚完成并通过健康检查"
                else
                    echo "警告：回滚完成但健康检查未通过，请检查服务状态" >&2
                fi
            else
                echo "没有可用的备份" >&2
                exit 1
            fi
        else
            echo "备份目录不存在" >&2
            exit 1
        fi
        ;;
    8|migrate)
        # V15 P2 25.2-C：危险操作权限校验
        require_root
        echo "执行数据库迁移..."
        # P0-D02：迁移改用后端内置 bingxi migrate run（移除 postgresql-client 依赖）
        source /etc/bingxi/.env
        export DATABASE_URL="postgres://${DATABASE__USERNAME}:${DATABASE__PASSWORD}@${DATABASE__HOST}:${DATABASE__PORT}/${DATABASE__NAME}?sslmode=disable"
        # V15 P2 25.2-A 修复：迁移失败必须返回非零退出码
        if /opt/bingxi-erp/backend/bingxi migrate run; then
            echo "迁移完成"
        else
            echo "错误：数据库迁移失败，请检查 DATABASE_URL 与后端日志" >&2
            exit 1
        fi
        ;;
    9|health)
        # v18 批次 48 修复 P0-8：健康检查端点路径从 /api/v1/erp/health 改为 /health
        curl -s http://127.0.0.1:8082/health 2>/dev/null | python3 -m json.tool 2>/dev/null || curl -s http://127.0.0.1:8082/health
        ;;
    0|version)
        echo "当前版本: $(cat $VERSION_FILE 2>/dev/null || echo 'unknown')"
        echo "后端状态: $(systemctl is-active $SERVICE_NAME)"
        echo "Nginx状态: $(systemctl is-active nginx)"
        ;;
    u|self-update)
        self_update
        ;;
    "")
        show_menu
        read -p "请输入数字选择操作: " choice
        # 清理输入，移除空格和换行
        choice=$(echo "$choice" | tr -d '[:space:]')
        if [ -z "$choice" ]; then
            echo "未输入任何内容"
            exit 1
        fi
        exec "$0" "$choice"
        ;;
    *)
        echo "未知命令: $1"
        show_menu
        exit 1
        ;;
esac
