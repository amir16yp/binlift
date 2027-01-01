pico-8 cartridge // http://www.pico-8.com
version 42
__lua__
#include shared.lua
local n=0
function check(name,got,want)
 n+=1
 if (tostr(got)!=tostr(want)) printh("FAIL "..name..": "..tostr(got).." want "..tostr(want))
end

if stat(6)=="back" then
 -- the third run: other.p8 loaded this cart again
 check("user data",peek(0x4300),43)
 check("cstore kept",sget(0,0),5)
 printh("checked "..n)
 stop()
end

check("include",shared,"yes")

-- mouse and typed keys are read after a frame
poke(0x5f2d,1)
flip()
check("mouse",stat(32)*1000+stat(33)*10+stat(34),20301)
check("key",stat(30),true)
check("typed",stat(31)..stat(31),"ok")

-- a textured line: the map's tile 1 has colour 9 in its first pixel
cls()
sset(8,0,9) mset(0,0,1)
tline(10,10,17,10,0,0)
check("tline",pget(10,10),9)
check("tline next",pget(11,10),0)

-- control codes
cls()
check("wide",print("\^wa",0,0,7),8)
check("width",print("\^x8a",0,10,7),8)
cls() print("\^iab",10,10,7)
check("invert",pget(9,9),7)
cls() print("\#8a",0,0,7)
check("solid",pget(3,0),8)
cls() print("\^.\255\0\0\0\0\0\0\0",0,0,7)
check("raw glyph",pget(7,0),7)
cls() print("\^j22x",0,0,7)
check("jump",pget(8,8),7)
cls() print("\fcx",0,0,7)
check("color code",pget(0,0),12)
poke(0x5600,8,8,8)
poke(0x5600+65*8,1,0,0,0,0,0,0,0)
cls() print("\014A\015",0,0,7)
check("custom font",pget(0,0),7)
print("\^@56000001\7")
check("poke code",peek(0x5600),7)

-- sound: an effect, an instrument made from it, and a beep in a string
poke(0x3200,24,0x0e) poke(0x3241,8)
poke(0x3200+68*8,24,0x8e) poke(0x3200+68*8+65,8)
sfx(8,0)
flip()
check("instrument plays",stat(46),8)
print("\as4c2eg")
flip()
check("audio code",stat(47)>=0 or stat(48)>=0 or stat(49)>=0,true)
music(-1) sfx(-1)

chosen=0
menuitem(1,"my item",function(b) chosen=b end)

-- another cart, and back
poke(0x4300,42)
poke(0,5)
cstore(0,0,1)
load("other.p8","back to first","hello")
