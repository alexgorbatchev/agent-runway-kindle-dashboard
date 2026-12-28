#!/usr/bin/lua
-- Blocking double-tap listener for Kindle Paperwhite 3 (/dev/input/event1).
-- Consumes 0% CPU while idle and runs dashboard-refresh.sh on two taps within 600ms.

local DEVICE = arg[1] or "/dev/input/event1"
local REFRESH_CMD = arg[2] or "/bin/sh /mnt/us/kindle-dashboard/dashboard-refresh.sh"
local DOUBLE_TAP_WINDOW_MS = 600
local DEBOUNCE_MS = 80
local COOLDOWN_MS = 4000

local EV_KEY = 1
local EV_ABS = 3
local BTN_TOUCH = 330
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

local f = assert(io.open(DEVICE, "rb"))
local last_tap_ms = 0
local last_refresh_ms = 0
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

    local is_tap_down = false
    if ev_type == EV_KEY and code == BTN_TOUCH then
        seen_btn_touch = true
        if value == 1 then
            is_tap_down = true
        end
    elseif not seen_btn_touch and ev_type == EV_ABS and code == ABS_MT_TRACKING_ID then
        if value >= 0 and not mt_down then
            mt_down = true
            is_tap_down = true
        elseif value < 0 then
            mt_down = false
        end
    end

    if is_tap_down then
        local now_ms = sec * 1000 + math.floor(usec / 1000)
        local delta = now_ms - last_tap_ms
        if delta >= DEBOUNCE_MS and delta <= DOUBLE_TAP_WINDOW_MS then
            if (now_ms - last_refresh_ms) >= COOLDOWN_MS then
                last_refresh_ms = now_ms
                last_tap_ms = 0
                os.execute(REFRESH_CMD .. " &")
            end
        else
            last_tap_ms = now_ms
        end
    end
end
