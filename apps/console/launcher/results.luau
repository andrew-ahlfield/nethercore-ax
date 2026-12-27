-- The match has a confirmed result. The last picture stays visible behind the
-- card, and the cartridge keeps running with neutral input.
local s
local quiet = {0,0x2b4663ff,0, 0x2b4663ff,0x14263bff,0x0a1522ff, 0,0x0a1522ff,0}
local focus = {0,0x3bd9d5ff,0, 0x3bd9d5ff,0x0b4450ff,0x3bd9d5ff, 0,0x3bd9d5ff,0}
local card = {0,0x35506dff,0, 0x35506dff,0x040a12f8,0x35506dff, 0,0x35506dff,0}
local white, dim, mint = 0xe2eeffff, 0x9fb3c8ff, 0x8bf5e1ff
local width, buttonWidth = 288, 216
local left = (480-width)//2

return function(event, p)
    local r = p.results
    if event == 'open' then
        -- Leaving ends an online match for everyone, so never focus it first.
        s = {focus=if p.online then 'close' else 'rematch'}
        return
    end
    local rows = {n=0}
    local function box(x, y, w, h, color)
        widgets.row(rows, nil, '', x, y, w, h, 480, 270)
        rows[rows.n][6] = color
    end
    -- Labels start 8 pixels into a row.
    local function center(text, y, ink, size, x, w)
        size = size or 8
        x, w = x or left, w or width
        local span = #text*size
        widgets.row(rows, nil, text, x + (w-span)//2 - 8, y, span+16, size+4, 480, 270)
        local row = rows[rows.n]
        row[6], row.parts, row.ink, row.size = 0, {}, ink, size
    end

    local count = #r.scores
    local columns = if count == 0 then 1 elseif count <= 2 then count elseif count <= 8 then 2 else 4
    local lines = (count+columns-1)//columns
    local big = count <= 2
    local pitch = if big then 38 else 14
    local choices = if p.online
        then {{'close', 'Stay in the match'}, {'quit', 'Leave match'}}
        else {{'rematch', 'Rematch'}, {'close', 'Back to game'}, {'quit', if r.exits then 'Quit' else 'Quit to My games'}}
    local note = if p.online then 24 else 0
    local height = 40 + lines*pitch + (if count > 0 then 8 else 0) + #choices*24 + note + 22
    local top = (270-height)//2

    box(0, 0, 480, 270, 0x02050a8c)
    widgets.row(rows, nil, '', left, top, width, height, 480, 270)
    local frame = rows[rows.n]
    frame.parts, frame.ink = {}, white
    widgets.frame(frame, card, function(...) frame.parts[#frame.parts+1] = {...} end)
    center(r.title, top+12, mint, 16)
    local y = top+40
    for i = 1, count do
        local score = r.scores[i]
        local cell = (width-32)//columns
        local x = left+16 + ((i-1)%columns)*cell
        local row = y + ((i-1)//columns)*pitch
        local ink = if score.won then mint else white
        if big then
            center(score.name, row, if score.won then mint else dim, 8, x, cell)
            center(score.value, row+13, ink, 16, x, cell)
        else
            center(score.name..'  '..score.value, row, ink, 8, x, cell)
        end
    end
    y += lines*pitch + (if count > 0 then 8 else 0)
    for i = 1, #choices do
        local id, label = choices[i][1], choices[i][2]
        -- The whole button is the target. Its centered label is a separate row.
        widgets.row(rows, id, '', (480-buttonWidth)//2, y, buttonWidth, 20, 480, 270)
        center(label, y+4, white)
        y += 24
    end
    if p.online then
        center('To rematch, leave and host again.', y, dim)
        center('Leaving ends it for everyone.', y+11, dim)
        y += note
    end
    center(if p.online then 'A / Enter Select    B / Esc Stay' else 'A / Enter Select    B / Esc Back', y+3, dim)

    if event == 'paint' then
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
    local id = if event == 'Escape' then 'close'
        elseif event == 'Rematch' and not p.online then 'rematch'
        else widgets.update(rows, s, event, p.x, p.y)
    if id then return {binding=id} end
end
