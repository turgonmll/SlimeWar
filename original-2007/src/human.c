/*
SlimeWar an Ataxx Clone
Copyright (C) 2006 Michael Levin

This program is free software; you can redistribute it and/or
modify it under the terms of the GNU General Public License
as published by the Free Software Foundation; either version 2
of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
*/
#include "head.h"
#include "image.h"
#include "board.h"
#include "stats.h"
#include "util.h"
#include <allegro.h>
extern int compy_timer;

//#define TIMECUTOFF

static int cango(Pos p,Pos p1){
	return abs(p.x - p1.x) < 3 && abs(p.y - p1.y) < 3;
}


int human(int *turn,int nothing,int time){
	static int newturn = 1;
	static Pos sel = {-1,-1};
	
	if(newturn){
		newturn = 0;
		compy_timer = time;
	}

	//dosen't work
	#ifdef TIMECUTOFF
		if(compy_timer <= 0)
            return computer(*turn,2,100);
	#endif
	
	if(mouse_b & 1){
		Pos p = getmousepos();
        if(getbrd(p) == *turn){
			if(sel.x != -1 && (sel.x != p.x || sel.y != p.y))
				display();
			sel = p;
			display_tile(sel,*turn);
			return 1;
		}else if (sel.x != -1 && cango(p,sel) && getbrd(p) == EMPTY) {
			domove(sel,p,*turn,time - compy_timer);
			sel.x = -1;
			*turn = nextturn(*turn);
			newturn = 1;
			return 1;
        }
    }
    return 0;
}
