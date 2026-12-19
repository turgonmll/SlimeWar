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
#ifndef BOARD_H
#define BOARD_H

int getbrd(Pos p);
void setbrd(Pos p, int val);
void resetpos(Pos p);
void pushbrd();
void popbrd();
int nxtpos();
void pluspos(int x);
void prepos();
void minuspos(int x);
void nxtrow();
void prerow();
void minusrow(int x);
int getpos();
int* getbrdplace();
void setbrdplace(int brdplace);
Pos getbrdcoordinates(int *brdplace);
void setbrdval(int brdplace,int val);
void setpos(int val);
int* get_entire_board();
void set_entire_board(int *tmp);
void initboard();
void deinitboard();
int compare_boards(int *brd1,int *brd2);

#endif
