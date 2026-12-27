-- A centered card with one column of buttons, drawn over a running game.
local quiet = {0,0x2b4663ff,0, 0x2b4663ff,0x14263bff,0x0a1522ff, 0,0x0a1522ff,0}
local focus = {0,0x3bd9d5ff,0, 0x3bd9d5ff,0x0b4450ff,0x3bd9d5ff, 0,0x3bd9d5ff,0}
local panel = {0,0x35506dff,0, 0x35506dff,0x040a12f8,0x35506dff, 0,0x35506dff,0}
local white, dim, mint = 0xe2eeffff, 0x9fb3c8ff, 0x8bf5e1ff
local width, buttonWidth = 288, 216
local left = (480-width)//2

-- Labels start 8 pixels into a row.
local function center(rows, text, y, ink, size, x, w)
    size = size or 8
    x, w = x or left, w or width
    local span = #text*size
    widgets.row(rows, nil, text, x + (w-span)//2 - 8, y, span+16, size+4, 480, 270)
    local row = rows[rows.n]
    row[6], row.parts, row.ink, row.size = 0, {}, ink, size
end

-- Dim the game and draw the empty card. Return the first line below its title.
local function open(rows, title, height)
    local top = (270-height)//2
    widgets.row(rows, nil, '', 0, 0, 480, 270, 480, 270)
    rows[rows.n][6] = 0x02050a8c
    widgets.row(rows, nil, '', left, top, width, height, 480, 270)
    local row = rows[rows.n]
    row.parts, row.ink = {}, white
    widgets.frame(row, panel, function(...) row.parts[#row.parts+1] = {...} end)
    center(rows, title, top+12, mint, 16)
    return top+40
end

-- Each choice is {id, label}. Return the line below the last one.
local function buttons(rows, choices, y)
    for i = 1, #choices do
        -- The whole button is the target. Its centered label is a separate row.
        widgets.row(rows, choices[i][1], '', (480-buttonWidth)//2, y, buttonWidth, 20, 480, 270)
        center(rows, choices[i][2], y+4, white)
        y += 24
    end
    return y
end

local function paint(rows, s)
    local index = widgets.resolve(rows, s)
    for i = 1, rows.n do
        local row = rows[i]
        if row.id then
            row.parts, row.ink = {}, white
            widgets.frame(row, if i == index then focus else quiet, function(...) row.parts[#row.parts+1] = {...} end)
        end
    end
    return nil, rows
end

return {open=open, center=center, buttons=buttons, paint=paint, left=left, width=width, white=white, dim=dim, mint=mint}
