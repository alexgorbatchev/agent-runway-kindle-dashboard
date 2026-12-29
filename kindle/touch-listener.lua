#!/usr/bin/lua
-- Blocking touch gesture listener for Kindle Paperwhite 3 (/dev/input/event1).
-- Consumes 0% CPU while idle:
--   - Single tap on the visual top-right flip button: runs dashboard-flip.sh
--   - Double-tap (2 taps within 600ms) elsewhere: runs dashboard-refresh.sh
--   - Press-and-hold (>= 4000ms): runs setup-hotspot.sh

local DEVICE = arg[1] or "/dev/input/event1"
local REFRESH_CMD = arg[2] or "/bin/sh /mnt/us/kindle-dashboard/dashboard-refresh.sh"
local SETUP_CMD = arg[3] or "/bin/sh /mnt/us/kindle-dashboard/setup-hotspot.sh"
local FLIP_CMD = arg[4] or "/bin/sh /mnt/us/kindle-dashboard/dashboard-flip.sh"

local SCREEN_MAX_X = 1071
local SCREEN_MAX_Y = 1447
local FLIP_ZONE_MIN_X = 930
local FLIP_ZONE_MAX_Y = 115

local DOUBLE_TAP_WINDOW_MS = 600
local DEBOUNCE_MS = 80
local REFRESH_COOLDOWN_MS = 4000
local FLIP_COOLDOWN_MS = 1500
local LONG_PRESS_MS = 4000
local SETUP_COOLDOWN_MS = 10000

local EV_KEY = 1
local EV_ABS = 3
local BTN_TOUCH = 330
local ABS_MT_POSITION_X = 53
local ABS_MT_POSITION_Y = 54
local ABS_MT_TRACKING_ID = 57

local function u16le(s, i)
    local a, b = s:byte(i, i + 1)
    return a + b * 256
end

local function u32le(s, i)
    local a, b, c, d = s:byte(i, i + 3)
    return a + b * 256 + c * 65536 + d * 16777216
end

local function s32le(s, i)
    local v = u32le(s, i)
    if v >= 2147483648 then
        return v - 4294967296
    end
    return v
end

local function is_flipped_180()
    local rf = io.open("/sys/class/graphics/fb0/rotate", "r")
    if not rf then
        return false
    end
    local content = rf:read("*a") or ""
    rf:close()
    return content:match("^%s*1%s*$") ~= nil
end

local function in_flip_button(x, y)
    if x < 0 or y < 0 then
        return false
    end
    local vx, vy = x, y
    if is_flipped_180() then
        vx = SCREEN_MAX_X - x
        vy = SCREEN_MAX_Y - y
    end
    return vx >= FLIP_ZONE_MIN_X and vy <= FLIP_ZONE_MAX_Y
end

local f = assert(io.open(DEVICE, "rb"))
local last_tap_ms = 0
local last_refresh_ms = 0
local last_flip_ms = 0
local last_setup_ms = 0
local press_down_ms = 0
local touch_x = -1
local touch_y = -1
local mt_down = false
local seen_btn_touch = false

while true do
    local chunk = f:read(16)
    if not chunk or #chunk < 16 then
        break
    end
    local sec = u32le(chunk, 1)
    local usec = u32le(chunk, 5)
    local ev_type = u16le(chunk, 9)
    local code = u16le(chunk, 11)
    local value = s32le(chunk, 13)

    if ev_type == EV_ABS then
        if code == ABS_MT_POSITION_X then
            touch_x = value
        elseif code == ABS_MT_POSITION_Y then
            touch_y = value
        end
    end

    local is_tap_down = false
    local is_tap_up = false
    if ev_type == EV_KEY and code == BTN_TOUCH then
        seen_btn_touch = true
        if value == 1 then
            is_tap_down = true
        elseif value == 0 then
            is_tap_up = true
        end
    elseif not seen_btn_touch and ev_type == EV_ABS and code == ABS_MT_TRACKING_ID then
        if value >= 0 and not mt_down then
            mt_down = true
            is_tap_down = true
        elseif value < 0 and mt_down then
            mt_down = false
            is_tap_up = true
        end
    end

    local now_ms = sec * 1000 + math.floor(usec / 1000)

    if is_tap_down then
        press_down_ms = now_ms
    elseif is_tap_up and press_down_ms > 0 then
        local hold_ms = now_ms - press_down_ms
        press_down_ms = 0
        if hold_ms >= LONG_PRESS_MS then
            last_tap_ms = 0
            if (now_ms - last_setup_ms) >= SETUP_COOLDOWN_MS then
                last_setup_ms = now_ms
                os.execute(SETUP_CMD .. " &")
            end
        elseif in_flip_button(touch_x, touch_y) then
            last_tap_ms = 0
            if (now_ms - last_flip_ms) >= FLIP_COOLDOWN_MS then
                last_flip_ms = now_ms
                os.execute(FLIP_CMD .. " &")
            end
        else
            local delta = now_ms - last_tap_ms
            if delta >= DEBOUNCE_MS and delta <= DOUBLE_TAP_WINDOW_MS then
                if (now_ms - last_refresh_ms) >= REFRESH_COOLDOWN_MS then
                    last_refresh_ms = now_ms
                    last_tap_ms = 0
                    os.execute(REFRESH_CMD .. " &")
                end
            else
                last_tap_ms = now_ms
            end
        end
    end
end
