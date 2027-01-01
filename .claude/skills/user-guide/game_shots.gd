# Put into a sandbox copy of the game by game_shots.py. Opens the menus the guide shows, and saves pictures.
extends Node

var out := OS.get_environment("GUIDE_OUT")


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	DisplayServer.window_set_position(Vector2i(-9000, 100))
	if OS.get_environment("GUIDE_RUN") == "menu":
		await _menu()
	else:
		await _sortie()
	get_tree().quit()


func _wait(seconds: float) -> void:
	await get_tree().create_timer(seconds, true, false, true).timeout


func _shot(title: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(out.path_join(title + ".png"))


func _find_menu() -> Node:
	for c in get_tree().root.get_children():
		if c.get("mods_page") != null:
			return c
	return null


func _menu() -> void:
	var menu: Node = null
	while menu == null:
		await _wait(1.0)
		menu = _find_menu()
	await _wait(4.0)
	get_node("/root/Game").set_setting("menu", "welcome_hidden", ProjectSettings.get_setting("application/config/version", ""))
	for n in get_tree().root.find_children("*", "Control", true, false):
		if n is Button and n.text.strip_edges() == "MAIN MENU" and n.is_visible_in_tree():
			n.pressed.emit()  # the welcome box of a new player
	await _wait(1.0)

	menu.mods_page.fill()
	menu._show_page("mods")
	menu.mods_page._toggle(get_node("/root/Mods").find_mod(OS.get_environment("GUIDE_TICK")))
	await _wait(1.5)
	await _shot("game-mods")

	var custom = load("res://scripts/custom_pilots.gd")
	var who := ["zero:kagari", "zero:tsukikage"]
	var characters: Array = custom.list()
	for i in mini(who.size(), characters.size()):
		custom.pick(who[i], String(characters[i]["id"]))
	menu.custom_page.fill()
	menu._show_page("custom")
	await _wait(4.0)
	menu.custom_page.fill()
	await _wait(1.0)
	await _shot("game-pilots")

	menu._show_page("settings")
	menu.settings_page.open_page("gameplay")
	await _wait(1.5)
	await _shot("game-language")

	menu._show_page("main")
	menu._open_loadout()
	await _wait(6.0)
	menu.loadout._show_tab("decals")
	await _wait(3.0)
	await _shot("game-decals")


func _sortie() -> void:
	await _wait(36.0)
	load("res://scripts/my_music.gd").set_channel("mine", true)
	await _wait(1.0)
	await _shot("game-music")
