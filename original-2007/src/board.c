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
#define RX 16
#define RY 16


static int *board,*brd,**brds;

int getbrd(Pos p){
	return 	*(board + (p.x + 2) + (p.y + 2)*RX);
}
void setbrd(Pos p, int val){
	*(board + (p.x + 2) + (p.y + 2)*RX) = val;
}
void resetpos(Pos p){
	brd = board + (p.x + 2) + (p.y + 2)*RX;
}

void pushbrd(){
	*brds = brd;
	brds++;
}
void popbrd(){
	--brds;
	brd = *brds;
}
int nxtpos(){
	return *(++brd);
}
void pluspos(int x){
	brd += x;
}
void prepos(){
	--brd;
}
void minuspos(int x){
	brd -= x;
}
void nxtrow(){
	brd += RX;
}
void prerow(){
	brd -= RX;
}
void minusrow(int x){
	brd -= RX * x;
}
int getpos(){
	return *brd;
}
int* getbrdplace(){
	return brd;
}
void setbrdplace(int brdplace){
	brd = ((int*)brdplace);
}
Pos getbrdcoordinates(int *brdplace){
	pushbrd();
	resetpos((Pos){0,0});
	Pos tmp = { (((int*)brdplace - (int*)board) % RX) - 2,
	 			(((int*)brdplace - (int*)board) / RX) - 2};
	popbrd();
	return tmp;
}

void setbrdval(int brdplace,int val){
	*((int*)brdplace) = val;
}

void setpos(int val){
	*brd = val;
}

int* get_entire_board(){
	int *tmp =  NEWINT(RX*RY),x;
    for(x = 0; x < RY*RX; ++x)
		tmp[x] = board[x];
	return tmp;
}

void set_entire_board(int *tmp){
	int x;
	for(x = 0; x < RY*RX; ++x)
		board[x] = tmp[x];
}
int compare_boards(int *brd1,int *brd2){
	int x;
	for(x = 0; x < RY*RX; ++x)
		if(brd1[x] != brd2[x])return 0;
 	return 1;
}

void initboard(){
    int x,y;
    brds = (int**)NEWINT(20);
    brd = board =  NEWINT((RX)*(RY));

   for(x = 0; x < 20; ++x)brds[x] = board +  2 +  2*RX;

    for(x = 0; x < RY*RX; ++x)
		board[x] = WALL;

	for(y = 0; y < Y; ++y){
		for(x = 0; x < X; ++x){
			Pos p = {x,y};
			setbrd(p,EMPTY);
		}
	}

	setbrd((Pos){0,0},1);
	setbrd((Pos){X-1,Y-1},1);
	setbrd((Pos){X-1,0},2);
	setbrd((Pos){0,Y-1},2);

}

void deinitboard(){
    free(brds);
    free(board);
}
