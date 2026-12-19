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
#include "stats.h"
#include "util.h"
#include "board.h"
#include "image.h"

typedef struct move{
	Pos from;Pos to;int turn;int time;int *con;
}Move;

extern int nummove,ANIMATE;
static int pnum[2],pdepth[2],ptime[2],type[2],maxmove,**boards;
static Move *moves;

void initstats(){
	pnum[0] = pnum[1] = 2;
	ptime[0] = ptime[1] = 0;
	pdepth[0] = pdepth[1] = 0;
	moves = NEWMOVE(500);
	boards = (int**)NEWINT(500);
	maxmove = 0;
}
void domove(Pos from,Pos to,int turn,int time){
	int *con;
	addtime(turn,time);
	if(!adjcent(from,to))
		setbrd(from,EMPTY);
	else
		changenumslimes(turn,1);
	pushbrd();
	resetpos(to);
	setpos(turn);
	con = convert(turn);
	animate(turn,con,from);
	display();
	popbrd();

	boards[nummove] = get_entire_board();
	moves[nummove] = (Move){from,to,turn,time,con};
}
int redomove(){
	if(maxmove > nummove){
		int tmp = ANIMATE;
		ANIMATE = 0;
		domove(moves[nummove].from,moves[nummove].to,moves[nummove].turn,moves[nummove].time);
		ANIMATE = tmp;
		++nummove;
		return 1;
	}
	return 0;
}
int undomove(){
	Pos from,to; int turn,time,*con;
	if(nummove){
		if(!maxmove)
			maxmove = nummove;
		--nummove;
		from = moves[nummove].from;	to = moves[nummove].to;
		turn = moves[nummove].turn;	time = moves[nummove].time;
		con = moves[nummove].con;
		
		addtime(turn,-time);
		if(!adjcent(from,to))
			setbrd(from,turn);
		else
			changenumslimes(turn,-1);
			
		pushbrd();
		resetpos(to);
		setpos(EMPTY);
		unconvert(turn,con);
		display();
		popbrd();
		return 1;
	}
	return 0;
}

void rmforwardmvs(){
	maxmove = 0;
}

int is_draw(){
	int x,rep = 0;
	for(x = nummove - 1; x >= 0; --x)
		if(compare_boards(boards[nummove],boards[x]) && nummove % 2 == x % 2)
			++rep;
	return (rep > 1);
}

int gettype(int turn){
	return type[turn - 1];
}
void settype(int turn,int t){
	type[turn - 1] = t;
}
int getnumslimes(int turn){
	return pnum[turn - 1];
}
int getnumempty(){
	return X*Y - pnum[0] - pnum[1];
}
void changenumslimes(int turn,int num){
	pnum[turn - 1] += num;
}
void setdepth(int turn,int depth){
	pdepth[turn - 1] = depth;
}
void addtime(int turn,int time){
	ptime[turn - 1] += time;
}
int getdepth(int turn){
	return pdepth[turn - 1];
}
int gettime(int turn){
	return ptime[turn - 1];
}


void deinitstats(){
	free(moves);
	free(boards);
}
