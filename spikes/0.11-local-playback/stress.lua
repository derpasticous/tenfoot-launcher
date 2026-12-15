-- Spike 0.11 stress run: writes what mpv measured for one clip when it ends.
-- The first two seconds (opening the file and the window) are not counted.
local opts = { out = "" }
require("mp.options").read_options(opts, "stress")
local last, first = nil, nil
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
end)
mp.register_event("shutdown", function()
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
