pico-8 cartridge // http://www.pico-8.com
__lua__
if stat(6)=="hello" and peek(0x4300)==42 then
 printh("other ok")
 poke(0x4300,43)
 load("features","","back")
end
printh("FAIL other: "..stat(6))
__gfx__
