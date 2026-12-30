extends Node

func _ready():
	var o := OS
	o.execute("ffmpeg", [])
	var h := HTTPRequest.new()
	add_child(h)
	o.call("exe" + "cute")
