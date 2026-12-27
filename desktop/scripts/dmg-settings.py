import os

compact = os.environ.get("VPN_DMG_COMPACT") == "1"
format = "ULMO" if compact else "UDZO"
files = [".build/compact/TunnelMend.app" if compact else "dist/TunnelMend.app"]
symlinks = {"Applications": "/Applications"}
icon = None if compact else "dist/TunnelMend.app/Contents/Resources/AppIcon.icns"
background = ".build/install.png"
window_rect = ((180, 160), (660, 390))
icon_size = 104
text_size = 15
icon_locations = {"TunnelMend.app": (162, 195), "Applications": (498, 195)}
