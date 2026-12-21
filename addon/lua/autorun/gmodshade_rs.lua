-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Copyright (C) 2026 Margen67
--
-- GModShade-rs test helpers: the `gmodshaders_test` command and the debugging console variables.
-- Untested in game when written; see .github/README.md.

AddCSLuaFile()

local MAP = "gm_construct"
local PLAYER_POS = Vector(-162, -912, -79.97)
local PLAYER_ANGLE = Angle(0, -90, 0)
local FIRST_X, LAST_X = 563, -867
local CUBE_Y, CUBE_Z = -1655, -48
local TEXT_Z = -90
local TAG = "gmodshade_test_name"

if SERVER then
    util.AddNetworkString("gmodshade_test")
end

----------------------------------------------------------------------------------------------
-- Server: teleport and spawn
----------------------------------------------------------------------------------------------
if SERVER then
    local model = CreateConVar("gmodshaders_test_model", "models/hunter/blocks/cube05x05x05.mdl",
        FCVAR_ARCHIVE, "Model of the cubes gmodshaders_test spawns")

    -- The lighting debugging ladder (test_lit_*) is only used with gmodshaders_debug_materials 1.
    local function materialNames(debug)
        local seen, names = {}, {}
        for _, file_name in ipairs(file.Find("materials/gmodshade/*.vmt", "GAME")) do
            local name = string.StripExtension(file_name):lower()
            if not seen[name] and (debug or not string.StartWith(name, "test_lit_")) then
                seen[name] = true
                names[#names + 1] = name
            end
        end
        table.sort(names)
        return names
    end

    local function clear()
        for _, ent in ipairs(ents.FindByClass("prop_physics")) do
            if ent:GetNWString(TAG, "") ~= "" then
                ent:Remove()
            end
        end
    end

    net.Receive("gmodshade_test", function(_, ply)
        local debug = net.ReadBool()
        if game.GetMap() ~= MAP then
            ply:PrintMessage(HUD_PRINTCONSOLE, "gmodshaders_test only works on " .. MAP .. ".")
            return
        end
        if not (game.SinglePlayer() or ply:IsSuperAdmin()) then
            ply:PrintMessage(HUD_PRINTCONSOLE, "gmodshaders_test needs singleplayer or a superadmin.")
            return
        end

        clear()
        ply:SetPos(PLAYER_POS)
        ply:SetEyeAngles(PLAYER_ANGLE)
        ply:SetLocalVelocity(Vector(0, 0, 0))

        local names = materialNames(debug)
        local step = #names > 1 and (LAST_X - FIRST_X) / (#names - 1) or 0
        for index, name in ipairs(names) do
            local ent = ents.Create("prop_physics")
            if IsValid(ent) then
                ent:SetModel(model:GetString())
                ent:SetPos(Vector(FIRST_X + step * (index - 1), CUBE_Y, CUBE_Z))
                ent:Spawn()
                ent:SetMaterial("gmodshade/" .. name)
                ent:SetNWString(TAG, name)
                local physics = ent:GetPhysicsObject()
                if IsValid(physics) then
                    physics:EnableMotion(false)
                end
            end
        end
        ply:PrintMessage(HUD_PRINTCONSOLE, "gmodshaders_test: spawned " .. #names .. " cubes.")
    end)
end

----------------------------------------------------------------------------------------------
-- Client: the command, the labels and the debugging variables
----------------------------------------------------------------------------------------------
if CLIENT then
    pcall(require, "gmodshade")

    concommand.Add("gmodshaders_test", function()
        if game.GetMap() ~= MAP then
            print("gmodshaders_test only works on " .. MAP .. ".")
            return
        end
        net.Start("gmodshade_test")
        net.WriteBool(GetConVar("gmodshaders_debug_materials"):GetBool())
        net.SendToServer()
    end, nil, "Teleports to the GModShade-rs test spot and spawns a cube for each gmodshade material (gm_construct only)")

    -- Unfiltered, non-antialiased text below each cube.
    surface.CreateFont("gmodshade_test_label", {
        font = "Courier New", size = 32, weight = 400, antialias = false,
    })

    local vertical = CreateClientConVar("gmodshaders_test_text_vertical", "1", true, false,
        "1: labels read top to bottom (they would overlap side by side), 0: horizontal")
    local height = CreateClientConVar("gmodshaders_test_text_height", tostring(TEXT_Z), true, false,
        "Height of the top of the labels gmodshaders_test draws")

    hook.Add("PostDrawTranslucentRenderables", "gmodshade_test_labels", function(depth, skybox)
        if skybox or game.GetMap() ~= MAP then return end
        local angle = vertical:GetBool() and Angle(90, 0, -90) or Angle(0, 180, 90)
        render.PushFilterMag(TEXFILTER.POINT)
        render.PushFilterMin(TEXFILTER.POINT)
        for _, ent in ipairs(ents.FindByClass("prop_physics")) do
            local name = ent:GetNWString(TAG, "")
            if name ~= "" then
                local origin = ent:GetPos()
                cam.IgnoreZ(true)
                cam.Start3D2D(Vector(origin.x, origin.y, height:GetFloat()), angle, 0.1)
                surface.SetFont("gmodshade_test_label")
                local width, text_height = surface.GetTextSize(name)
                local x = vertical:GetBool() and 0 or -width / 2
                -- Opaque black behind the text, with a small margin.
                draw.NoTexture()
                surface.SetDrawColor(0, 0, 0, 255)
                surface.DrawRect(x - 4, -2, width + 8, text_height + 4)
                surface.SetTextColor(255, 255, 255, 255)
                surface.SetTextPos(x, 0)
                surface.DrawText(name)
                cam.End3D2D()
                cam.IgnoreZ(false)
            end
        end
        render.PopFilterMin()
        render.PopFilterMag()
    end)

    -- Debugging variables. The native module reads garrysmod/data/gmodshade-rs_settings.txt,
    -- which is rewritten whenever one of these changes. All defaults means "no debugging aid".
    local settings = {
        light_scale = CreateClientConVar("gmodshaders_light_scale", "1", true, false,
            "Multiplier on the lit shader's lighting"),
        flashlight_scale = CreateClientConVar("gmodshaders_flashlight_scale", "1", true, false,
            "Multiplier on the flashlight colour in the flashlight pass"),
        skip_cookie_srgb = CreateClientConVar("gmodshaders_skip_cookie_srgb", "0", true, false,
            "1: read the flashlight cookie as linear, not sRGB (reload materials)"),
        skip_srgb = CreateClientConVar("gmodshaders_skip_srgb", "0", true, false,
            "1: no sRGB read/write on lit materials (reload materials)"),
        skip_vertex_lit = CreateClientConVar("gmodshaders_skip_vertex_lit", "0", true, false,
            "1: do not mark lit materials vertex lit (reload materials)"),
        skip_ambient_cube = CreateClientConVar("gmodshaders_skip_ambient_cube", "0", true, false,
            "1: do not upload the ambient cube"),
        skip_reset = CreateClientConVar("gmodshaders_skip_reset", "0", true, false,
            "1: do not reset the snapshot state first (reload materials)"),
        vertex_format = CreateClientConVar("gmodshaders_vertex_format", "", true, false,
            "Hexadecimal vertex format override, empty for none (reload materials)"),
        lit_vs_test = CreateClientConVar("gmodshaders_lit_vs_test", "0", true, false,
            "1: lit materials use the test vertex shader (reload materials)"),
        debug_materials = CreateClientConVar("gmodshaders_debug_materials", "0", true, false,
            "1: enable the lighting debugging materials (test_lit_*, reload materials)"),
        shader_model = CreateClientConVar("gmodshaders_shader_model", "30", true, false,
            "30 or 20: shader model of the unlit test shader (reload materials)"),
        lit_ps_test = CreateClientConVar("gmodshaders_lit_ps_test", "0", true, false,
            "1: lit materials use the test pixel shader (reload materials)"),
    }

    local function write()
        local lines = {}
        for name, convar in pairs(settings) do
            lines[#lines + 1] = name .. "=" .. convar:GetString()
        end
        table.sort(lines)
        file.Write("gmodshade-rs_settings.txt", table.concat(lines, "\n") .. "\n")
    end

    local function changed()
        write()
        -- Snapshot-time switches only apply once the materials are rebuilt.
        timer.Create("gmodshade_reload", 0.5, 1, function()
            RunConsoleCommand("mat_reloadallmaterials")
        end)
    end

    for name in pairs(settings) do
        cvars.AddChangeCallback("gmodshaders_" .. name, changed, "gmodshade_rs")
    end
    write()
end
