#!/bin/sh
# Launch zellij with the left-sidebar layout in an isolated .try/ config dir
# (never touches ~/.config/zellij)
set -e
TRY_DIR="${MISE_CONFIG_ROOT:-.}/.try/zellij"
mkdir -p "$TRY_DIR/plugins" "$TRY_DIR/layouts"
cp "$WASM" "$TRY_DIR/plugins/$PLUGIN_NAME.wasm"
sed "s|file:\~/.config/zellij/plugins/[^\"]*|file:$TRY_DIR/plugins/$PLUGIN_NAME.wasm|g" \
    examples/vertical-tabs-left.kdl > "$TRY_DIR/layouts/vertical-tabs-left.kdl"
zellij --config-dir "$TRY_DIR" --layout vertical-tabs-left
