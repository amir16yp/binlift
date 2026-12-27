#!/bin/sh
# Rebuilds this disc image from the sources. Needs nasm (set $NASM if it is not
# on the PATH) and perl. build.cmd does the same on Windows.
#
# usage: build.sh [-o OUTPUT]
#
# src/.../main.asm are assembled, files/... are copied, and both are written
# into a copy of original.iso. A file may grow only as far as the space it
# already occupies (to the end of its last sector or cluster).
set -eu
root=$(cd "$(dirname "$0")" && pwd)
output=$root/@NAME@.iso
while [ $# -gt 0 ]; do
    case $1 in
        -o) output=${2:?-o needs a value}; shift 2 ;;
        *) echo "usage: build.sh [-o OUTPUT]" >&2; exit 1 ;;
    esac
done
mkdir -p "$root/obj"
exec perl - "$root" "$output" "${NASM:-nasm}" <<'PERL'
use strict;
use warnings;
use JSON::PP;
my ($root, $output, $nasm) = @ARGV;
sub slurp { open my $f, '<:raw', $_[0] or die "cannot read $_[0]: $!\n"; local $/; my $b = <$f>; defined $b ? $b : '' }

my $image = slurp("$root/original.iso");
# The boot sector is written last: nothing else may overwrite it.
my @items = @{ decode_json(slurp("$root/disc.json")) };
my ($number, $assembled, $changed) = (0, 0, 0);
$| = 1;
for my $item (@items) {
    $number++;
    (my $source = "$root/$item->{source}") =~ tr{\\}{/};
    my $bytes;
    if ($item->{assemble}) {
        print "  [$number/", scalar @items, "] assembling $item->{source}\n";
        system($nasm, qw(-f bin -w-all -o), "$root/obj/current.bin", $source) == 0
            or die "cannot assemble $item->{source}\n";
        $bytes = slurp("$root/obj/current.bin");
        $assembled++;
    } else {
        $bytes = slurp($source);
    }
    my @extents = @{ $item->{extents} };
    my $room = 0;
    $room += $_->[1] for @extents;
    my $length = length $bytes;
    die "$item->{source} is $length bytes, but there is room for $room\n" if $length > $room;
    # Untouched files keep even the unused bytes after their end.
    my $old = substr(join('', map { substr $image, $_->[0], $_->[1] } @extents), 0, $item->{size});
    next if $old eq $bytes;
    $changed++;
    my $padded = $bytes . "\0" x ($room - $length);
    my $done = 0;
    for my $e (@extents) {
        substr($image, $e->[0], $e->[1]) = substr $padded, $done, $e->[1];
        $done += $e->[1];
    }
    if ($length != $item->{size} && defined $item->{size_field}) {
        substr($image, $item->{size_field}, 4) = pack 'V', $length;
        substr($image, $item->{size_field} + 4, 4) = pack 'N', $length if $item->{big_endian_too};
    }
}
open my $f, '>:raw', $output or die "cannot write $output: $!\n";
print $f $image;
close $f or die "cannot write $output: $!\n";
print "assembled $assembled sources; $changed files differ from the original\nbuilt $output\n";
PERL
