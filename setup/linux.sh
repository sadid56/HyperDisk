#!/bin/bash

REPO="sadid56/HyperDisk"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons"
APP_NAME="hyperdisk"
DISPLAY_NAME="HyperDisk"
ICON_URL="https://raw.githubusercontent.com/${REPO}/main/src/assets/icon.svg"

show_help() {
    echo "HyperDisk Linux Installer Script"
    echo "Usage:"
    echo "  setup/linux.sh [option]"
    echo ""
    echo "Options:"
    echo "  (no option)  Install or update to the latest Linux release"
    echo "  --uninstall  Uninstall HyperDisk from your user directories"
    echo "  --help, -h   Show this help message"
}

uninstall_linux() {
    echo "Uninstalling ${DISPLAY_NAME} from Linux..."

    if [ -f "$BIN_DIR/$APP_NAME" ]; then
        rm "$BIN_DIR/$APP_NAME"
        echo "Removed binary from $BIN_DIR/$APP_NAME"
    fi

    if [ -f "$DESKTOP_DIR/$APP_NAME.desktop" ]; then
        rm "$DESKTOP_DIR/$APP_NAME.desktop"
        echo "Removed desktop entry from $DESKTOP_DIR/$APP_NAME.desktop"
    fi

    if [ -f "$ICON_DIR/$APP_NAME.svg" ]; then
        rm "$ICON_DIR/$APP_NAME.svg"
        echo "Removed icon from $ICON_DIR/$APP_NAME.svg"
    fi

    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1
    fi

    echo "${DISPLAY_NAME} uninstalled successfully!"
}

pick_linux_asset_from_json() {
    local JSON="$1"
    local HAS_AR_AND_TAR="$2"
    DOWNLOAD_URL=""
    IS_DEB=false
    IS_TAR_GZ=false

    if ! echo "$JSON" | grep -q '"browser_download_url"'; then
        return 1
    fi

    if [ "$HAS_AR_AND_TAR" = true ]; then
        DOWNLOAD_URL=$(echo "$JSON" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.deb" | head -n 1 | cut -d'"' -f4)
        if [ -n "$DOWNLOAD_URL" ]; then
            IS_DEB=true
            return 0
        fi
    fi

    DOWNLOAD_URL=$(echo "$JSON" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.tar\.gz" | grep -iv "source" | head -n 1 | cut -d'"' -f4)
    if [ -n "$DOWNLOAD_URL" ]; then
        IS_TAR_GZ=true
        return 0
    fi

    DOWNLOAD_URL=$(echo "$JSON" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.AppImage" | head -n 1 | cut -d'"' -f4)
    if [ -n "$DOWNLOAD_URL" ]; then
        return 0
    fi

    return 1
}

install_linux() {
    mkdir -p "$BIN_DIR"
    mkdir -p "$DESKTOP_DIR"
    mkdir -p "$ICON_DIR"

    echo "Checking latest release of ${DISPLAY_NAME} on GitHub..."
    LATEST_RELEASE=$(curl -s "https://api.github.com/repos/${REPO}/releases/latest")
    VERSION=$(echo "$LATEST_RELEASE" | grep '"tag_name":' | sed -E 's/.*"tag_name":\s*"([^"]+)".*/\1/')

    HAS_AR_AND_TAR=false
    if command -v ar >/dev/null 2>&1 && command -v tar >/dev/null 2>&1; then
        HAS_AR_AND_TAR=true
    fi

    DOWNLOAD_URL=""
    IS_DEB=false
    IS_TAR_GZ=false

    if ! pick_linux_asset_from_json "$LATEST_RELEASE" "$HAS_AR_AND_TAR"; then
        RECENT_RELEASES=$(curl -s "https://api.github.com/repos/${REPO}/releases?per_page=10")
        if pick_linux_asset_from_json "$RECENT_RELEASES" "$HAS_AR_AND_TAR"; then
            VERSION=$(echo "$DOWNLOAD_URL" | sed -E 's/.*\/download\/([^/]+)\/.*/\1/')
        fi
    fi

    # Fallback if GitHub API rate limit is exceeded
    if [ -z "$VERSION" ]; then
        VERSION=$(curl -sI "https://github.com/${REPO}/releases/latest" | grep -i '^location:' | tr -d '\r' | sed -E 's/.*\/tag\/([^[:space:]]+).*/\1/')
    fi

    if [ -z "$VERSION" ]; then
        echo "Error: Could not retrieve latest version from GitHub."
        exit 1
    fi

    echo "Release version selected: ${VERSION}"

    # 2. Fallback to scraping the expanded assets page if API rate limited
    if [ -z "$DOWNLOAD_URL" ]; then
        ASSET_PATHS=$(curl -sL "https://github.com/${REPO}/releases/expanded_assets/${VERSION}" | grep -o "/${REPO}/releases/download/[^\"]*")
        if [ "$HAS_AR_AND_TAR" = true ]; then
            RELATIVE_URL=$(echo "$ASSET_PATHS" | grep -i "\.deb" | head -n 1)
            if [ -n "$RELATIVE_URL" ]; then
                IS_DEB=true
                DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
            fi
        fi
        if [ -z "$DOWNLOAD_URL" ]; then
            RELATIVE_URL=$(echo "$ASSET_PATHS" | grep -i "\.tar\.gz" | grep -iv "source" | head -n 1)
            if [ -n "$RELATIVE_URL" ]; then
                IS_TAR_GZ=true
                DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
            fi
        fi
        if [ -z "$DOWNLOAD_URL" ]; then
            RELATIVE_URL=$(echo "$ASSET_PATHS" | grep -i "\.AppImage" | head -n 1)
            if [ -n "$RELATIVE_URL" ]; then
                DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
            fi
        fi
    fi

    if [ -z "$DOWNLOAD_URL" ]; then
        echo "Error: Could not find suitable release asset (.deb, .tar.gz, or .AppImage) for version ${VERSION}."
        exit 1
    fi
    ASSET_NAME=$(basename "$DOWNLOAD_URL")

    if [ "$IS_DEB" = true ]; then
        echo "Downloading ${ASSET_NAME} (Debian package extraction)..."
        TEMP_DIR=$(mktemp -d)
        TEMP_FILE="$TEMP_DIR/package.deb"
        curl -L -o "$TEMP_FILE" "$DOWNLOAD_URL"
        if [ $? -ne 0 ] || [ ! -s "$TEMP_FILE" ]; then
            echo "Error: Failed to download .deb package."
            rm -rf "$TEMP_DIR"
            exit 1
        fi

        echo "Extracting from .deb package..."
        DATA_FILE=$(ar t "$TEMP_FILE" | grep '^data.tar')
        if [ -z "$DATA_FILE" ]; then
            echo "Error: Could not locate data archive in .deb package."
            rm -rf "$TEMP_DIR"
            exit 1
        fi

        TAR_OPTS="-xf"
        if echo "$DATA_FILE" | grep -q '\.gz$'; then
            TAR_OPTS="-xzf"
        elif echo "$DATA_FILE" | grep -q '\.xz$'; then
            TAR_OPTS="-xJf"
        elif echo "$DATA_FILE" | grep -q '\.zst$'; then
            TAR_OPTS="--zstd -xf"
        fi

        mkdir -p "$TEMP_DIR/extracted"
        ar p "$TEMP_FILE" "$DATA_FILE" | tar $TAR_OPTS - -C "$TEMP_DIR/extracted"
        if [ $? -ne 0 ] || [ ! -f "$TEMP_DIR/extracted/usr/bin/hyperdisk" ]; then
            echo "Error: Failed to extract binary from .deb package."
            rm -rf "$TEMP_DIR"
            exit 1
        fi

        mv "$TEMP_DIR/extracted/usr/bin/hyperdisk" "$BIN_DIR/$APP_NAME"
        chmod +x "$BIN_DIR/$APP_NAME"
        echo "Installed native binary to $BIN_DIR/$APP_NAME"

        DEB_DESKTOP=$(find "$TEMP_DIR/extracted" -path "*/share/applications/*.desktop" | head -n 1)
        if [ -n "$DEB_DESKTOP" ]; then
            sed -e "s|^Exec=.*|Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 ${BIN_DIR}/${APP_NAME}|" \
                -e "s|^Icon=.*|Icon=${APP_NAME}|" \
                "$DEB_DESKTOP" > "$DESKTOP_DIR/$APP_NAME.desktop"
            chmod +x "$DESKTOP_DIR/$APP_NAME.desktop"
            echo "Installed desktop entry from package to $DESKTOP_DIR/$APP_NAME.desktop"
        else
            echo "Creating desktop shortcut entry..."
            cat > "$DESKTOP_DIR/$APP_NAME.desktop" <<DEOF
[Desktop Entry]
Name=${DISPLAY_NAME}
Comment=Disk Storage Analyzer
Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 ${BIN_DIR}/${APP_NAME}
Icon=${APP_NAME}
Terminal=false
Type=Application
Categories=Utility;System;
DEOF
            chmod +x "$DESKTOP_DIR/$APP_NAME.desktop"
        fi

        DEB_ICONS_FOUND=false
        while IFS= read -r icon_file; do
            [ -z "$icon_file" ] && continue
            REL_PATH=$(echo "$icon_file" | sed "s|$TEMP_DIR/extracted/usr/share/||")
            DEST_PATH="$HOME/.local/share/$REL_PATH"
            mkdir -p "$(dirname "$DEST_PATH")"
            cp "$icon_file" "$DEST_PATH"
            DEB_ICONS_FOUND=true
        done <<< "$(find "$TEMP_DIR/extracted" -path "*/share/icons/*" -type f 2>/dev/null)"

        if [ "$DEB_ICONS_FOUND" = true ]; then
            echo "Installed icons from package"
            if command -v gtk-update-icon-cache >/dev/null 2>&1; then
                for theme_dir in "$HOME/.local/share/icons/"*/; do
                    gtk-update-icon-cache -f -t "$theme_dir" >/dev/null 2>&1 || true
                done
            fi
        else
            echo "Downloading icon..."
            curl -s -L -o "$ICON_DIR/$APP_NAME.svg" "$ICON_URL"
            if [ $? -eq 0 ]; then
                echo "Installed icon to $ICON_DIR/$APP_NAME.svg"
            else
                echo "Warning: Failed to download icon."
            fi
        fi

        rm -rf "$TEMP_DIR"

    elif [ "$IS_TAR_GZ" = true ]; then
        echo "Downloading ${ASSET_NAME}..."
        TEMP_DIR=$(mktemp -d)
        TEMP_FILE="$TEMP_DIR/archive.tar.gz"
        curl -L -o "$TEMP_FILE" "$DOWNLOAD_URL"
        if [ $? -ne 0 ] || [ ! -s "$TEMP_FILE" ]; then
            echo "Error: Failed to download archive."
            rm -rf "$TEMP_DIR"
            exit 1
        fi

        echo "Extracting ${ASSET_NAME}..."
        tar -xzf "$TEMP_FILE" -C "$TEMP_DIR"

        BINARY_PATH=$(find "$TEMP_DIR" -type f -executable | head -n 1)
        if [ -z "$BINARY_PATH" ]; then
            BINARY_PATH=$(find "$TEMP_DIR" -type f ! -name "archive.tar.gz" | head -n 1)
        fi

        if [ -z "$BINARY_PATH" ]; then
            echo "Error: Could not find binary inside extracted archive."
            rm -rf "$TEMP_DIR"
            exit 1
        fi

        mv "$BINARY_PATH" "$BIN_DIR/$APP_NAME"
        chmod +x "$BIN_DIR/$APP_NAME"
        rm -rf "$TEMP_DIR"
        echo "Installed binary to $BIN_DIR/$APP_NAME"

        echo "Downloading icon..."
        curl -s -L -o "$ICON_DIR/$APP_NAME.svg" "$ICON_URL"
        if [ $? -eq 0 ]; then
            echo "Installed icon to $ICON_DIR/$APP_NAME.svg"
        else
            echo "Warning: Failed to download icon."
        fi

        echo "Creating desktop shortcut entry..."
        cat > "$DESKTOP_DIR/$APP_NAME.desktop" <<EOF
[Desktop Entry]
Name=${DISPLAY_NAME}
Comment=Disk Storage Analyzer
Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 ${BIN_DIR}/${APP_NAME}
Icon=${ICON_DIR}/${APP_NAME}.svg
Terminal=false
Type=Application
Categories=Utility;System;
EOF
        chmod +x "$DESKTOP_DIR/$APP_NAME.desktop"

    else
        echo "Downloading ${ASSET_NAME} (AppImage fallback)..."
        TEMP_FILE=$(mktemp)
        curl -L -o "$TEMP_FILE" "$DOWNLOAD_URL"
        if [ $? -ne 0 ] || [ ! -s "$TEMP_FILE" ]; then
            echo "Error: Failed to download AppImage."
            rm -f "$TEMP_FILE"
            exit 1
        fi

        mv "$TEMP_FILE" "$BIN_DIR/$APP_NAME"
        chmod +x "$BIN_DIR/$APP_NAME"
        echo "Installed binary to $BIN_DIR/$APP_NAME"

        echo "Downloading icon..."
        curl -s -L -o "$ICON_DIR/$APP_NAME.svg" "$ICON_URL"
        if [ $? -eq 0 ]; then
            echo "Installed icon to $ICON_DIR/$APP_NAME.svg"
        else
            echo "Warning: Failed to download icon."
        fi

        echo "Creating desktop shortcut entry..."
        cat > "$DESKTOP_DIR/$APP_NAME.desktop" <<EOF
[Desktop Entry]
Name=${DISPLAY_NAME}
Comment=Disk Storage Analyzer
Exec=env WEBKIT_DISABLE_DMABUF_RENDERER=1 ${BIN_DIR}/${APP_NAME}
Icon=${ICON_DIR}/${APP_NAME}.svg
Terminal=false
Type=Application
Categories=Utility;System;
EOF
        chmod +x "$DESKTOP_DIR/$APP_NAME.desktop"
    fi

    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1
    fi

    case :$PATH: in
        *:$BIN_DIR:*) ;;
        *) echo "Note: Please ensure '$BIN_DIR' is added to your shell PATH (e.g. inside ~/.bashrc or ~/.zshrc)." ;;
    esac

    echo "${DISPLAY_NAME} ${VERSION} installed/updated successfully on Linux!"
}

case "$1" in
    --uninstall)
        uninstall_linux
        ;;
    --help|-h)
        show_help
        ;;
    *)
        if [ -n "$1" ]; then
            echo "Unknown option: $1"
            show_help
            exit 1
        fi
        install_linux
        ;;
esac
