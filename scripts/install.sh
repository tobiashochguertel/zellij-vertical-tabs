#!/bin/sh
# Install the plugin into ~/.config/zellij/plugins (plus legacy alias)
set -e
mkdir -p "$ZELLIJ_CONFIG/plugins"
cp "$WASM" "$ZELLIJ_CONFIG/plugins/$PLUGIN_NAME.wasm"
cp "$WASM" "$ZELLIJ_CONFIG/plugins/zellij-vertical-tabs.wasm"
echo "Installed $ZELLIJ_CONFIG/plugins/$PLUGIN_NAME.wasm (+ legacy alias)"
