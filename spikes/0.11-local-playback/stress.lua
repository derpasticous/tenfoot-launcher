-- Spike 0.11 stress run: writes what mpv measured for one clip when it ends.
-- The first two seconds (opening the file and the window) are not counted.
-- With a log file it also adds one line a second, to follow live.
-- With a number it names the clip in the corner, so a viewer can say which one was jerky.
local opts = { out = "", log = "", number = "", name = "" }
require("mp.options").read_options(opts, "stress")
local last, first = nil, nil
local log = opts.log ~= "" and io.open(opts.log, "a") or nil
local told = nil
mp.add_periodic_timer(0.25, function()
    local t = mp.get_property_number("time-pos")
    if not t or t < 2 then return end
    local now = {
        t = t,
        clock = mp.get_time(),
        late = mp.get_property_number("frame-drop-count", 0),
        decoder = mp.get_property_number("decoder-frame-drop-count", 0),
        hwdec = mp.get_property("hwdec-current", "no"),
        fps = mp.get_property_number("container-fps", 0),
        w = mp.get_property_number("width", 0),
        h = mp.get_property_number("height", 0),
        codec = mp.get_property("video-format", ""),
        pixel = mp.get_property("video-params/hw-pixelformat") or mp.get_property("video-params/pixelformat", ""),
        screen = mp.get_property_number("display-fps", 0),
    }
    first = first or now
    last = now
    told = told or now
    local wall = now.clock - told.clock
    if log and wall >= 1 then
        local missed = (now.late - told.late) + (now.decoder - told.decoder)
        local shown = math.max(0, (now.t - told.t) * now.fps - missed) / wall
        log:write(string.format("%s  %5.1f s  %5.1f of %.0f fps  missed %d  %s  %s\n", os.date("%H:%M:%S"), t, shown, now.fps,
            missed, now.hwdec, mp.get_property("filename", "")))
        log:flush()
        told = now
    end
end)
mp.observe_property("container-fps", "number", function(_, fps)
    if opts.number == "" or not fps then return end
    local names = { h264 = "H.264", hevc = "HEVC", av1 = "AV1", vp9 = "VP9" }
    local codec = mp.get_property("video-format", "")
    local label = mp.create_osd_overlay("ass-events")
    label.data = string.format("{\\an7\\pos(40,30)\\fs64\\b1\\bord4}CLIP %s{\\fs40}   %sp at %.0f   %s   %s", opts.number,
        mp.get_property("height", "?"), fps, names[codec] or codec, opts.name)
    label:update()
end)
mp.register_event("shutdown", function()
    if log then log:close() end
    local f = io.open(opts.out, "w")
    if not f then return end
    if last then
        f:write(string.format(
            '{"codec":"%s","pixel":"%s","width":%d,"height":%d,"fps":%.3f,"screenHz":%.2f,"hwdec":"%s","seconds":%.2f,"wall":%.2f,"late":%d,"decoder":%d}',
            last.codec, last.pixel, last.w, last.h, last.fps, last.screen, last.hwdec,
            last.t - first.t, last.clock - first.clock, last.late - first.late, last.decoder - first.decoder))
    end
    f:close()
end)
