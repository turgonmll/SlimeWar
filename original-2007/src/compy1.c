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
/*
	AlphaBeta
*/


#include "head.h"
#include "board.h"
#include "util.h"
#include "stats.h"
static int alphabeta(int turn,int depth,int alpha,int beta);
static int startalpha(int turn,int depth,int alpha,int beta,int *allmoves);

extern int compy_timer;
static int bestmove = 0;
static int numturns = 0;

static int* domv(int turn,int to,int from){
	int *converted;

	setbrdplace(to);
	if(from == -1)
        changenumslimes(turn,1);
	else
		setbrdval(from,EMPTY);
	setpos(turn);
	converted = (int*)convert(turn);

	return converted;
}
static int undomv(int turn,int to,int from,int *converted){
	if(from == -1)
    	changenumslimes(turn,-1);
	else
		setbrdval(from,turn);

	setbrdplace(to);
	setpos(EMPTY);

	unconvert(turn,converted);
}


int* compy1(int turn,int maxdepth){

	int depth,best,*to,*from,*tmp = (int*)getallmoves(turn);
	numturns = 0;
	startalpha(turn,1,-1000,1000,tmp);
	best = bestmove;

	for(depth = 1; compy_timer > 0 && depth <= maxdepth;++depth){
		startalpha(turn,depth,-1000,1000,tmp);
		best = bestmove;
	}
	setdepth(turn,depth - 1);
	to_file("compy1 nodes searched %d",numturns);
	to = tmp + best;
	from = tmp + 100 + best;
	int *ret =  NEWINT(2);
	ret[0] = *to;
	ret[1] = *from;
	free(tmp);
	return ret;
}


static int startalpha(int turn,int depth,int alpha,int beta,int *allmoves){
    int *to,*from,*tmp,*converted;
	int x,val;
	tmp = to = allmoves;
	from = to + 100;
	pushbrd();

	for(x = 0;x < *tmp; ++x){

		++to;++from;
        converted = domv(turn,*to,*from);
        val = -alphabeta(nextturn(turn),depth - 1,-beta,-alpha);
 		undomv(turn,*to,*from,converted);
 		
		if(val >= beta){
			popbrd();
			bestmove = x + 1;
			return val;
		}else if(val > alpha)
			bestmove = x + 1;
			alpha = val;
	}
	popbrd();
	return alpha;
}

static int alphabeta(int turn,int depth,int alpha,int beta){

	if(depth == 0){
        numturns++;
		return (getnumslimes(turn) - getnumslimes(nextturn(turn)));
	}

	int *to,*from,x,*tmp,val,*converted;

	tmp = to = (int*)getallmoves(turn);

	if(*tmp == 0){
		free(tmp);
		numturns++;
		return (getnumslimes(turn) - getnumslimes(nextturn(turn)));
	}

	from = to + 100;

	pushbrd();
	for(x = 0;x < *tmp; ++x){

		++to;++from;
        converted = domv(turn,*to,*from);
        val = -alphabeta(nextturn(turn),depth - 1,-beta,-alpha);
 		undomv(turn,*to,*from,converted);

		 if(val >= beta){
			free(tmp);
			popbrd();
			return val;
		}else if(val > alpha)
			alpha = val;
	}
	free(tmp);
	popbrd();
	return alpha;
}


