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
/**********************************
 *    util.h                      *
 *    Michael Levin               *
 *    November 2006               *
 **********************************/


#ifndef UTIL_H
#define UTIL_H

int* convert(int turn);
int nextturn(int turn);
int adjcent(Pos p,Pos p1);
void to_file(char* msg, ... );
void clearfile();
int* getmoves(int turn);
void unconvert(int turn,int *uncon);
int* getadjpos(int turn,int pos);
int* getallmoves(int turn);
int gameover(int turn);

#endif
