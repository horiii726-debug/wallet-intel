#!/bin/bash
# replace.sh FILE OLDFILE NEWFILE: the exact text of OLDFILE (must occur exactly once in FILE) becomes NEWFILE's text
perl -e 'my ($f,$o,$n)=@ARGV; local $/; open my $F,"<",$f or die "read $f"; my $t=<$F>; close $F;
  open my $O,"<",$o or die; my $a=<$O>; open my $N,"<",$n or die; my $b=<$N>;
  my ($c,$p)=(0,-1); while(($p=index($t,$a,$p+1))>=0){$c++} die "$f: old text found $c times (need 1)\n" unless $c==1;
  my $i=index($t,$a); substr($t,$i,length $a)=$b; open my $W,">",$f or die; print $W $t; close $W; print "ok $f\n";' "$1" "$2" "$3"
