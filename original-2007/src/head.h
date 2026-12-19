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
#define EMPTY 0
#define WALL 3
#define COMPUTER 1
#define HUMAN 0
#ifndef NULL
	#define NULL 0
#endif
#ifndef MAX
	#define MIN(x,y)     (((x) < (y)) ? (x) : (y))
	#define MAX(x,y)     (((x) > (y)) ? (x) : (y))
#endif
#ifndef __cplusplus
	#define C
#else
	#include <iostream>
	#include "malloc.h"
#endif
#define NEWINT(x) (int*)(malloc(sizeof(int)*x))
#define NEWCHAR(x) (char*)(malloc(x))
#define NEWCHARPT(x) (char**)(malloc(sizeof(char*)*x))
#define NEWMOVE(x) (Move*)(malloc(sizeof(Move)*x))
#define NEWBITBOARD(x) (Bitboard*)(malloc(sizeof(Bitboard)*x))
typedef int (*Player)(int*,int,int);

typedef struct pos{
       int x,y;
}Pos;

extern int X,Y;
int computer(int*,int,int);
int human(int*,int,int);
void init();
void deinit();
